pub mod approval;

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use crate::core::auth::MinecraftSession;
use crate::core::error::{AppError, AppResult};
use crate::core::instances::Instance;
use crate::core::java::detect::JavaInstallation;
use crate::core::mojang::rules::{RuleEnv, rules_allow_in};
use crate::core::mojang::version::{
    Argument, Library, StringOrVec, VersionJson, artifact_path, native_download_for,
    version_asset_index_id,
};
use crate::core::paths::AppPaths;

/// How this launch differs from the defaults: the architecture the game runs
/// as, a window size, and the player's own extra arguments.
#[derive(Debug, Clone, Default)]
pub struct LaunchOptions {
    pub arch: String,
    pub window: Option<(u32, u32)>,
    pub jvm_args: Vec<String>,
    pub game_args: Vec<String>,
}

/// Splits arguments the way a shell would for plain words: spaces separate,
/// quotes group, a backslash escapes the next character.
pub fn split_args(text: &str) -> AppResult<Vec<String>> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut started = false;
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (None, '"' | '\'') => {
                quote = Some(c);
                started = true;
            }
            (_, '\\') if quote != Some('\'') => {
                if let Some(next) = chars.next() {
                    current.push(next);
                    started = true;
                }
            }
            (None, c) if c.is_whitespace() => {
                if started {
                    args.push(std::mem::take(&mut current));
                    started = false;
                }
            }
            (_, c) => {
                current.push(c);
                started = true;
            }
        }
    }
    if quote.is_some() {
        return Err(AppError::new("launch_args", crate::core::i18n::pick("启动参数里有没配对的引号。", "Unmatched quote in the launch arguments.")));
    }
    if started {
        args.push(current);
    }
    Ok(args)
}

#[derive(Debug, Clone)]
pub struct LaunchSpec {
    pub java_path: PathBuf,
    pub args: Vec<String>,
    pub game_dir: PathBuf,
}

/// Whether the version's launch arguments know `--quickPlaySingleplayer`
/// (Minecraft 1.20 and later), which opens a world straight from launch.
pub fn supports_quick_play(version: &VersionJson) -> bool {
    offers(version, "--quickPlaySingleplayer")
}

/// Whether the version joins a server through `--quickPlayMultiplayer`
/// (1.20+). Older versions take `--server` and `--port` instead.
pub fn supports_quick_play_multiplayer(version: &VersionJson) -> bool {
    offers(version, "--quickPlayMultiplayer")
}

fn offers(version: &VersionJson, flag: &str) -> bool {
    version
        .arguments
        .as_ref()
        .is_some_and(|arguments| offers_argument(&arguments.game, flag))
}

fn offers_argument(game: &[Argument], flag: &str) -> bool {
    game.iter().any(|argument| match argument {
        Argument::Plain(value) => value == flag,
        Argument::Conditional { value, .. } => value.values().iter().any(|v| v == flag),
    })
}

#[allow(clippy::too_many_arguments)]
pub fn build_spec(
    paths: &AppPaths,
    instance: &Instance,
    version: &VersionJson,
    java: &JavaInstallation,
    session: &MinecraftSession,
    client_id: &str,
    memory_mb: u32,
    options: &LaunchOptions,
) -> AppResult<LaunchSpec> {
    let arch = if options.arch.is_empty() { std::env::consts::ARCH } else { options.arch.as_str() };
    let env = RuleEnv { arch, custom_resolution: options.window.is_some() };
    paths.ensure_instance_dirs(&instance.id)?;
    let classpath = validate_and_classpath(paths, instance, version, env)?;
    prepare_natives(paths, &instance.id, version, env)?;
    let (width, height) = options.window.unwrap_or((854, 480));

    let separator = if cfg!(windows) { ";" } else { ":" };
    let classpath_string = classpath.join(separator);
    let game_dir = paths.instance_game_dir(&instance.id);
    let natives_dir = paths.instance_natives_dir(&instance.id);
    let asset_index = version_asset_index_id(version)
        .unwrap_or(&version.assets)
        .to_string();
    let game_assets = legacy_assets(paths, &game_dir, &asset_index)?;

    let log_config = version
        .logging
        .as_ref()
        .and_then(|logging| logging.client.as_ref())
        .and_then(|client| {
            let file_name = crate::core::mojang::version::log_config_name(client);
            let path = paths.assets.join("log_configs").join(file_name);
            path.exists().then_some(path)
        });

    let placeholders: HashMap<&str, String> = HashMap::from([
        ("auth_player_name", session.username.clone()),
        ("version_name", instance.version_id.clone()),
        ("game_directory", game_dir.to_string_lossy().to_string()),
        ("assets_root", paths.assets.to_string_lossy().to_string()),
        ("assets_index_name", asset_index),
        ("game_assets", game_assets.to_string_lossy().to_string()),
        ("auth_uuid", session.uuid.clone()),
        ("auth_access_token", session.access_token.clone()),
        ("auth_xuid", session.xuid.clone().unwrap_or_default()),
        ("clientid", client_id.to_string()),
        (
            "auth_session",
            format!("token:{}:{}", session.access_token, session.uuid),
        ),
        ("user_properties", "{}".to_string()),
        ("user_type", session.user_type.clone()),
        ("version_type", instance.version_type.clone()),
        (
            "natives_directory",
            natives_dir.to_string_lossy().to_string(),
        ),
        ("classpath", classpath_string),
        ("classpath_separator", separator.to_string()),
        (
            "library_directory",
            paths.libraries.to_string_lossy().to_string(),
        ),
        ("launcher_name", "Islet".to_string()),
        ("launcher_version", env!("CARGO_PKG_VERSION").to_string()),
        ("resolution_width", width.to_string()),
        ("resolution_height", height.to_string()),
        (
            "path",
            log_config
                .as_ref()
                .map(|path| path.to_string_lossy().to_string())
                .unwrap_or_default(),
        ),
    ]);

    let mut jvm_args = Vec::new();
    if let Some(arguments) = &version.arguments {
        push_arguments(&mut jvm_args, &arguments.jvm, &placeholders, env);
    }
    // Forge's bootstrap excludes the vanilla jar by its launcher filename.
    // Our shared cache calls it client.jar instead of <version>.jar.
    adapt_client_ignore_list(&mut jvm_args, &instance.version_id);
    if !jvm_args
        .iter()
        .any(|arg| arg == "-cp" || arg == "-classpath" || arg == "--class-path")
    {
        jvm_args.push("-cp".to_string());
        jvm_args.push(placeholders["classpath"].clone());
    }
    if !jvm_args
        .iter()
        .any(|arg| arg.starts_with("-Djava.library.path="))
    {
        jvm_args.push(format!(
            "-Djava.library.path={}",
            natives_dir.to_string_lossy()
        ));
    }
    if !jvm_args
        .iter()
        .any(|arg| arg.starts_with("-Dminecraft.launcher.brand="))
    {
        jvm_args.push("-Dminecraft.launcher.brand=Islet".to_string());
    }
    if !jvm_args
        .iter()
        .any(|arg| arg.starts_with("-Dminecraft.launcher.version="))
    {
        jvm_args.push(format!(
            "-Dminecraft.launcher.version={}",
            env!("CARGO_PKG_VERSION")
        ));
    }
    if let Some(logging) = version
        .logging
        .as_ref()
        .and_then(|logging| logging.client.as_ref())
        && log_config.is_some()
    {
        let argument = fill_placeholders(&logging.argument, &placeholders);
        if !jvm_args.iter().any(|existing| existing == &argument) {
            jvm_args.push(argument);
        }
    }

    // Large Forge/NeoForge modpacks can exceed Windows's 32,767-character
    // CreateProcess limit when -cp is passed inline; Java 9+ reads @argfiles.
    // On Windows, Java's native launcher reads @argfiles in the ANSI code page
    // rather than UTF-8, so only offload early when paths are pure ASCII, and
    // keep non-ASCII paths inline via UTF-16 CreateProcessW until necessary.
    if java.major >= 9 {
        offload_classpath_argfile(&mut jvm_args, &natives_dir, cfg!(windows))?;
    }

    let mut args = vec![
        format!("-Xmx{memory_mb}M"),
        format!("-Xms{}M", memory_mb.min(1024)),
    ];
    args.extend(default_jvm_flags(java.major, memory_mb, &jvm_args, &options.jvm_args));
    args.extend(jvm_args);
    // The player's own JVM arguments come last, so an -Xmx of theirs wins.
    args.extend(options.jvm_args.iter().cloned());
    args.push(version.main_class.clone());

    let mut game_args = Vec::new();
    if let Some(arguments) = &version.arguments {
        push_arguments(&mut game_args, &arguments.game, &placeholders, env);
    } else if let Some(legacy) = &version.minecraft_arguments {
        for token in legacy.split_whitespace() {
            game_args.push(fill_placeholders(token, &placeholders));
        }
        // Old versions take the window size as plain arguments.
        if options.window.is_some() && !game_args.iter().any(|arg| arg == "--width") {
            game_args.extend(["--width".to_string(), width.to_string(), "--height".to_string(), height.to_string()]);
        }
    }
    args.extend(game_args);
    args.extend(options.game_args.iter().cloned());

    for arg in &args {
        if arg.contains("${") {
            tracing::warn!(argument = %arg, "unresolved launch placeholder");
        }
    }

    Ok(LaunchSpec {
        java_path: PathBuf::from(&java.path),
        args,
        game_dir,
    })
}

fn push_arguments(
    output: &mut Vec<String>,
    arguments: &[Argument],
    placeholders: &HashMap<&str, String>,
    env: RuleEnv,
) {
    for argument in arguments {
        match argument {
            Argument::Plain(value) => {
                output.push(fill_placeholders(value, placeholders));
            }
            Argument::Conditional { rules, value } => {
                if rules_allow_in(rules, env) {
                    match value {
                        StringOrVec::Single(value) => {
                            output.push(fill_placeholders(value, placeholders));
                        }
                        StringOrVec::Many(values) => {
                            for value in values {
                                output.push(fill_placeholders(value, placeholders));
                            }
                        }
                    }
                }
            }
        }
    }
}

pub(crate) fn fill_placeholders(value: &str, placeholders: &HashMap<&str, String>) -> String {
    if !value.contains("${") {
        return value.to_string();
    }
    let mut out = String::with_capacity(value.len());
    let mut rest = value;
    while let Some(start) = rest.find("${") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let Some(end) = after.find('}') else {
            // No closing brace remains anywhere in `rest`; flush linearly.
            out.push_str(&rest[start..]);
            return out;
        };
        if !after[..end].contains("${") {
            let key = &after[..end];
            if let Some(replacement) = placeholders.get(key) {
                out.push_str(replacement);
            } else {
                out.push_str(&rest[start..start + 2 + end + 1]);
            }
            rest = &after[end + 1..];
        } else {
            out.push_str("${");
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

fn adapt_client_ignore_list(args: &mut [String], version: &str) {
    let vanilla = format!("{version}.jar");
    for arg in args {
        if let Some(list) = arg.strip_prefix("-DignoreList=")
            && list.split(',').any(|name| name == vanilla)
            && !list.split(',').any(|name| name == "client.jar")
        {
            arg.push_str(",client.jar");
        }
    }
}

/// Safe JVM defaults (Mojang's G1GC pause tuning, UTF-8 stream encoding and
/// Log4j2 lookup hardening), skipped individually whenever the profile or the
/// player already sets a competing flag.
fn default_jvm_flags(
    java_major: u32,
    memory_mb: u32,
    profile_args: &[String],
    user_args: &[String],
) -> Vec<String> {
    let has = |pred: &dyn Fn(&str) -> bool| {
        profile_args.iter().chain(user_args.iter()).any(|arg| pred(arg))
    };
    let mut flags = Vec::new();
    if memory_mb >= 2048
        && !has(&|a| {
            (a.starts_with("-XX:+Use") || a.starts_with("-XX:-Use")) && a.ends_with("GC")
        })
    {
        let region_size = if memory_mb >= 4096 {
            "-XX:G1HeapRegionSize=32M"
        } else {
            "-XX:G1HeapRegionSize=16M"
        };
        flags.extend(
            [
                "-XX:+UnlockExperimentalVMOptions",
                "-XX:+UseG1GC",
                "-XX:G1NewSizePercent=20",
                "-XX:G1ReservePercent=20",
                "-XX:MaxGCPauseMillis=50",
                region_size,
            ]
            .into_iter()
            .map(String::from),
        );
    }
    if !has(&|a| a.contains("DisableExplicitGC")) {
        flags.push("-XX:+DisableExplicitGC".to_string());
    }
    if !has(&|a| a.starts_with("-Dfile.encoding=")) {
        flags.push("-Dfile.encoding=UTF-8".to_string());
    }
    if java_major >= 19 {
        if !has(&|a| a.starts_with("-Dstdout.encoding=")) {
            flags.push("-Dstdout.encoding=UTF-8".to_string());
        }
        if !has(&|a| a.starts_with("-Dstderr.encoding=")) {
            flags.push("-Dstderr.encoding=UTF-8".to_string());
        }
    } else if java_major >= 17 {
        if !has(&|a| a.starts_with("-Dsun.stdout.encoding=")) {
            flags.push("-Dsun.stdout.encoding=UTF-8".to_string());
        }
        if !has(&|a| a.starts_with("-Dsun.stderr.encoding=")) {
            flags.push("-Dsun.stderr.encoding=UTF-8".to_string());
        }
    }
    if !has(&|a| a.starts_with("-Dlog4j2.formatMsgNoLookups=")) {
        flags.push("-Dlog4j2.formatMsgNoLookups=true".to_string());
    }
    flags
}

/// Quotes one token for a JDK 9+ `@argfile`, where `\` inside `"..."` is an
/// escape character (so Windows path separators must be doubled).
pub(crate) fn format_argfile_token(token: &str) -> String {
    let mut out = String::with_capacity(token.len() + 8);
    out.push('"');
    for ch in token.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

fn offload_classpath_argfile(
    jvm_args: &mut Vec<String>,
    natives_dir: &Path,
    windows: bool,
) -> AppResult<bool> {
    let Some(pos) = jvm_args
        .iter()
        .position(|arg| arg == "-cp" || arg == "-classpath" || arg == "--class-path")
    else {
        return Ok(false);
    };
    let Some(cp) = jvm_args.get(pos + 1) else {
        return Ok(false);
    };
    let min_len = if windows {
        if cp.is_ascii() && natives_dir.to_string_lossy().is_ascii() {
            4096
        } else {
            24_000
        }
    } else {
        16_384
    };
    if cp.len() <= min_len {
        return Ok(false);
    }
    let argfile = natives_dir.join("classpath.args");
    let content = format!("-cp {}\n", format_argfile_token(cp));
    crate::core::util::atomic_write_cache(&argfile, content.as_bytes())?;
    jvm_args.splice(pos..=pos + 1, [format!("@{}", argfile.to_string_lossy())]);
    Ok(true)
}

fn validate_and_classpath(
    paths: &AppPaths,
    instance: &Instance,
    version: &VersionJson,
    env: RuleEnv,
) -> AppResult<Vec<String>> {
    let client = paths.client_jar(&instance.version_id);
    if !client.exists() {
        return Err(not_ready());
    }
    let mut entries = Vec::with_capacity(version.libraries.len() + 1);
    let mut seen = HashSet::with_capacity(version.libraries.len() + 1);
    for library in &version.libraries {
        if !rules_allow_in(&library.rules, env) {
            continue;
        }
        if let Some(relative) = classpath_artifact(library) {
            let path = paths.library_path(&relative);
            if !path.exists() {
                return Err(not_ready());
            }
            if seen.insert(path.clone()) {
                entries.push(path.to_string_lossy().to_string());
            }
        }
    }
    if let Some(index) = &version.asset_index
        && !paths.asset_index(&index.id).exists()
    {
        return Err(not_ready());
    }
    if seen.insert(client.clone()) {
        entries.push(client.to_string_lossy().to_string());
    }
    Ok(entries)
}

/// Native-only libraries (jinput-platform and similar in pre-1.13 versions)
/// ship just a classifier jar, so there is no main jar to require or load.
fn classpath_artifact(library: &Library) -> Option<String> {
    let native_only = library.natives.is_some()
        && library
            .downloads
            .as_ref()
            .is_some_and(|downloads| downloads.artifact.is_none());
    if native_only {
        None
    } else {
        artifact_path(library)
    }
}

fn not_ready() -> AppError {
    AppError::new("instance_not_ready", crate::core::i18n::pick("世界文件不完整，请先下载或修复。", "The world's files are incomplete; install or repair it first."))
}

#[derive(serde::Serialize)]
struct NativeStampEntry {
    relative: String,
    bytes: u64,
    modified_ms: i64,
    exclude: Vec<String>,
}

const NATIVES_SUBDIRS: &[&str] = &["java", "jna", "lwjgl", "netty"];
const NATIVES_STAMP_FILE: &str = ".natives-stamp.json";

fn prepare_natives(paths: &AppPaths, instance_id: &str, version: &VersionJson, env: RuleEnv) -> AppResult<()> {
    let natives_dir = paths.instance_natives_dir(instance_id);
    let mut jars: Vec<(PathBuf, Vec<String>)> = Vec::new();
    let mut stamp_entries: Vec<NativeStampEntry> = Vec::new();

    for library in &version.libraries {
        if !rules_allow_in(&library.rules, env) || library.natives.is_none() {
            continue;
        }
        let relative = if let Some(native) = native_download_for(library, env.arch) {
            native.path.clone()
        } else {
            None
        }
        .or_else(|| artifact_path(library));
        let Some(relative) = relative else {
            continue;
        };
        let jar = paths.library_path(&relative);
        let Ok(meta) = fs::metadata(&jar) else {
            return Err(not_ready());
        };
        let modified_ms = meta
            .modified()
            .ok()
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |elapsed| elapsed.as_millis() as i64);
        let exclude = library
            .extract
            .as_ref()
            .and_then(|extract| extract.exclude.clone())
            .unwrap_or_default();
        stamp_entries.push(NativeStampEntry {
            relative,
            bytes: meta.len(),
            modified_ms,
            exclude: exclude.clone(),
        });
        jars.push((jar, exclude));
    }

    let expected_stamp = serde_json::to_vec(&stamp_entries).ok();
    let stamp_path = natives_dir.join(NATIVES_STAMP_FILE);
    if let Some(expected) = expected_stamp.as_deref()
        && NATIVES_SUBDIRS.iter().all(|subdir| natives_dir.join(subdir).is_dir())
        && fs::read(&stamp_path).ok().as_deref() == Some(expected)
    {
        return Ok(());
    }

    if natives_dir.exists() {
        fs::remove_dir_all(&natives_dir)?;
    }
    fs::create_dir_all(&natives_dir)?;
    // Modern versions point java.library.path / jna / lwjgl / netty at
    // subdirectories of the instance natives directory.
    for subdir in NATIVES_SUBDIRS {
        fs::create_dir_all(natives_dir.join(subdir))?;
    }

    for (jar, exclude) in &jars {
        extract_native_jar(jar, &natives_dir, exclude)?;
    }
    if let Some(expected) = expected_stamp {
        let _ = crate::core::util::atomic_write_cache(&stamp_path, &expected);
    }
    Ok(())
}

fn extract_native_jar(jar: &Path, natives_dir: &Path, exclude: &[String]) -> AppResult<()> {
    const MAX_NATIVE_BYTES: u64 = 512 * 1024 * 1024;
    let file = fs::File::open(jar).map_err(|err| {
        AppError::detail(
            "natives",
            crate::core::i18n::pick("打开本地库失败，请重新下载版本。", "Couldn't open a native library; download the version again."),
            err.to_string(),
        )
    })?;
    let mut archive = zip::ZipArchive::new(BufReader::with_capacity(32 * 1024, file))
        .map_err(|err| AppError::detail("natives", crate::core::i18n::pick("读取本地库压缩包失败。", "Couldn't read a native library archive."), err.to_string()))?;
    crate::core::util::extract_zip_filtered(
        &mut archive,
        natives_dir,
        MAX_NATIVE_BYTES,
        "natives",
        "本地库压缩包超出 512 MB 或包含符号链接。",
        "A native library archive exceeds 512 MB or contains symbolic links.",
        |raw_name| {
            let Ok(relative) = crate::core::java::runtime::safe_archive_path(raw_name) else {
                return Ok(None);
            };
            let name = relative.to_string_lossy().replace('\\', "/");
            if name.starts_with("META-INF/")
                || name == "META-INF"
                || exclude.iter().any(|excluded| {
                    let trimmed = excluded.trim_end_matches('/');
                    name == trimmed || name.starts_with(excluded.as_str())
                })
            {
                return Ok(None);
            }
            Ok(Some(relative))
        },
    )?;
    Ok(())
}

fn contains_bytes(haystack: &[u8], needle: &[u8]) -> bool {
    let Some((&first, rest)) = needle.split_first() else {
        return true;
    };
    let mut pos = 0;
    while pos + needle.len() <= haystack.len() {
        let Some(offset) = haystack[pos..].iter().position(|&b| b == first) else {
            return false;
        };
        let idx = pos + offset;
        if idx + needle.len() > haystack.len() {
            return false;
        }
        if &haystack[idx + 1..idx + needle.len()] == rest {
            return true;
        }
        pos = idx + 1;
    }
    false
}

/// Minecraft 1.7.2 and older read assets by name, not by hash: 1.6–1.7.2
/// from `assets/virtual/<index>`, earlier versions from the game folder's
/// `resources`. The shared hashed objects are copied (or hard-linked) there
/// before each launch, as the official launcher does. Returns the folder for
/// `${game_assets}`; newer versions just get the assets root.
fn legacy_assets(paths: &AppPaths, game_dir: &std::path::Path, index_id: &str) -> AppResult<PathBuf> {
    let Ok(safe_index_id) = crate::core::util::safe_child_name(index_id, "asset_index", "资源索引名无效。", "Invalid asset index id.") else {
        return Ok(paths.assets.clone());
    };
    let Ok(bytes) = fs::read(paths.asset_index(safe_index_id)) else {
        return Ok(paths.assets.clone());
    };
    // Modern asset indexes (1.13+) have thousands of hashed objects and neither
    // legacy flag; skip deserializing the entire JSON map on the fast path.
    if !contains_bytes(&bytes, b"\"virtual\"") && !contains_bytes(&bytes, b"\"map_to_resources\"") {
        return Ok(paths.assets.clone());
    }
    let index: crate::core::mojang::version::AssetIndexJson = serde_json::from_slice(&bytes)?;
    let root = if index.map_to_resources {
        game_dir.join("resources")
    } else if index.virtual_ {
        paths.assets.join("virtual").join(safe_index_id)
    } else {
        return Ok(paths.assets.clone());
    };
    for (name, object) in &index.objects {
        if object.hash.len() != 40 || !object.hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            continue;
        }
        let Ok(relative) = crate::core::java::runtime::safe_archive_path(name) else {
            continue;
        };
        let target = root.join(relative);
        if fs::metadata(&target).is_ok_and(|meta| meta.len() == object.size) {
            continue;
        }
        let source = paths.asset_object(&object.hash);
        if !source.is_file() {
            continue;
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        let _ = fs::remove_file(&target);
        if fs::hard_link(&source, &target).is_err() {
            fs::copy(&source, &target)?;
        }
    }
    Ok(root)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn launch_arguments_split_like_a_shell() {
        assert_eq!(split_args("").unwrap(), Vec::<String>::new());
        assert_eq!(
            split_args(r#"-Xss4M  -Dname="a b" 'c d' e\ f"#).unwrap(),
            vec!["-Xss4M", "-Dname=a b", "c d", "e f"]
        );
        assert_eq!(split_args(r#"-Dempty="""#).unwrap(), vec!["-Dempty="]);
        assert!(split_args(r#"-Dbad="open"#).is_err());
    }

    #[test]
    fn quick_play_follows_the_version_arguments() {
        // Shape of the 1.20+ feature-gated argument in Mojang's version JSON.
        let modern: Vec<Argument> = serde_json::from_str(
            r#"["--username","${auth_player_name}",
                {"rules":[{"action":"allow","features":{"is_quick_play_singleplayer":true}}],
                 "value":["--quickPlaySingleplayer","${quickPlaySingleplayer}"]}]"#,
        )
        .unwrap();
        assert!(offers_argument(&modern, "--quickPlaySingleplayer"));
        assert!(!offers_argument(&modern, "--quickPlayMultiplayer"));
        let older: Vec<Argument> =
            serde_json::from_str(r#"["--username","${auth_player_name}","--demo"]"#).unwrap();
        assert!(!offers_argument(&older, "--quickPlaySingleplayer"));
    }

    #[test]
    fn forge_excludes_cached_vanilla_jar_without_excluding_client_extra() {
        let mut args = vec!["-DignoreList=asm,1.20.1.jar".to_string()];
        adapt_client_ignore_list(&mut args, "1.20.1");
        assert_eq!(args[0], "-DignoreList=asm,1.20.1.jar,client.jar");
        adapt_client_ignore_list(&mut args, "1.20.1");
        assert_eq!(args[0].matches("client.jar").count(), 1);
        let mut older = vec!["-DignoreList=asm".into()];
        adapt_client_ignore_list(&mut older, "1.12.2");
        assert_eq!(older[0], "-DignoreList=asm");
    }

    #[test]
    fn native_only_library_has_no_classpath_jar() {
        // Shape of jinput-platform 2.0.5 in the 1.12.2 version JSON.
        let native_only: Library = serde_json::from_str(
            r#"{"name":"net.java.jinput:jinput-platform:2.0.5",
                "downloads":{"classifiers":{"natives-windows":{"path":"x.jar","sha1":"0","size":1,"url":"https://e/x.jar"}}},
                "natives":{"windows":"natives-windows"}}"#,
        )
        .unwrap();
        assert_eq!(classpath_artifact(&native_only), None);
        // Fabric libraries have neither downloads nor natives.
        let fabric: Library =
            serde_json::from_str(r#"{"name":"net.fabricmc:fabric-loader:0.16.0"}"#).unwrap();
        assert!(classpath_artifact(&fabric).is_some());
    }

    #[test]
    fn old_versions_get_assets_by_name() {
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::from_root(dir.path()).unwrap();
        let hash = "0123456789abcdef0123456789abcdef01234567";
        fs::create_dir_all(paths.asset_object(hash).parent().unwrap()).unwrap();
        fs::write(paths.asset_object(hash), b"ogg").unwrap();
        fs::create_dir_all(&paths.asset_indexes).unwrap();
        let object = format!(r#"{{"sound/step/grass1.ogg":{{"hash":"{hash}","size":3}},"../escape":{{"hash":"{hash}","size":3}}}}"#);
        fs::write(paths.asset_index("legacy"), format!(r#"{{"virtual":true,"objects":{object}}}"#)).unwrap();
        fs::write(paths.asset_index("pre-1.6"), format!(r#"{{"map_to_resources":true,"objects":{object}}}"#)).unwrap();
        fs::write(paths.asset_index("17"), format!(r#"{{"objects":{object}}}"#)).unwrap();
        let game = dir.path().join("game");

        let virtual_root = legacy_assets(&paths, &game, "legacy").unwrap();
        assert_eq!(virtual_root, paths.assets.join("virtual/legacy"));
        assert_eq!(fs::read(virtual_root.join("sound/step/grass1.ogg")).unwrap(), b"ogg");
        assert!(!paths.assets.join("virtual/escape").exists());

        let resources = legacy_assets(&paths, &game, "pre-1.6").unwrap();
        assert_eq!(resources, game.join("resources"));
        assert!(resources.join("sound/step/grass1.ogg").is_file());

        assert_eq!(legacy_assets(&paths, &game, "17").unwrap(), paths.assets);
    }

    #[test]
    fn default_jvm_flags_respect_explicit_user_gc_and_encoding() {
        let defaults = default_jvm_flags(21, 4096, &[], &[]);
        assert!(defaults.iter().any(|f| f == "-XX:+UseG1GC"));
        assert!(defaults.iter().any(|f| f == "-XX:G1HeapRegionSize=32M"));
        assert!(defaults.iter().any(|f| f == "-Dfile.encoding=UTF-8"));
        assert!(defaults.iter().any(|f| f == "-Dstdout.encoding=UTF-8"));
        assert!(defaults.iter().any(|f| f == "-Dlog4j2.formatMsgNoLookups=true"));

        let java17_2g = default_jvm_flags(17, 2048, &[], &[]);
        assert!(java17_2g.iter().any(|f| f == "-XX:G1HeapRegionSize=16M"));
        assert!(java17_2g.iter().any(|f| f == "-Dsun.stdout.encoding=UTF-8"));

        let custom_gc = default_jvm_flags(
            21,
            4096,
            &[],
            &["-XX:+UseZGC".to_string(), "-Dfile.encoding=GBK".to_string()],
        );
        assert!(!custom_gc.iter().any(|f| f == "-XX:+UseG1GC"));
        assert!(!custom_gc.iter().any(|f| f.starts_with("-Dfile.encoding=")));
    }

    #[test]
    fn long_classpath_moves_to_escaped_argfile() {
        let dir = tempfile::tempdir().unwrap();
        let cp = r#"C:\Users\Player\AppData\Roaming\Islet\libraries\net\fabricmc\loader.jar;C:\more\jars.jar"#;
        let mut args = vec!["-Dfoo=1".into(), "-cp".into(), cp.repeat(80)];
        assert!(offload_classpath_argfile(&mut args, dir.path(), true).unwrap());
        assert_eq!(args.len(), 2);
        assert!(args[1].starts_with('@'));
        let written = fs::read_to_string(dir.path().join("classpath.args")).unwrap();
        assert!(written.starts_with("-cp \"C:\\\\Users\\\\Player\\\\"));
        assert!(written.ends_with("\"\n"));

        // Non-ASCII Windows classpaths stay inline below 24 KB to avoid ANSI codepage garbling.
        let cn_cp = r#"C:\Users\小明\AppData\Roaming\Islet\libraries\a.jar;"#.repeat(120);
        let mut cn_args = vec!["-cp".into(), cn_cp];
        assert!(!offload_classpath_argfile(&mut cn_args, dir.path(), true).unwrap());
        assert_eq!(cn_args.len(), 2);
    }

    #[test]
    fn fill_placeholders_replaces_known_keys_in_single_pass() {
        let map = HashMap::from([("a", "1".to_string()), ("b", "${a}".to_string())]);
        assert_eq!(fill_placeholders("plain-arg", &map), "plain-arg");
        assert_eq!(fill_placeholders("-D${a}=${b}-${unknown}", &map), "-D1=${a}-${unknown}");
        assert_eq!(fill_placeholders("${open${a}", &map), "${open1");
    }

    #[test]
    fn prepare_natives_reuses_stamp_and_reextracts_on_jar_change() {
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::from_root(dir.path()).unwrap();
        let jar_rel = "org/lwjgl/lwjgl-natives.jar";
        let jar_path = paths.library_path(jar_rel);
        fs::create_dir_all(jar_path.parent().unwrap()).unwrap();
        let write_jar = |payload: &[u8]| {
            let mut z = zip::ZipWriter::new(fs::File::create(&jar_path).unwrap());
            z.start_file("liblwjgl.so", zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(payload).unwrap();
            z.finish().unwrap();
        };
        write_jar(b"v1");
        let version: VersionJson = serde_json::from_str(&format!(
            r#"{{
                "id":"1.21",
                "type":"release",
                "mainClass":"net.minecraft.client.main.Main",
                "libraries":[{{
                    "name":"org.lwjgl:lwjgl:3.3",
                    "downloads":{{"classifiers":{{"natives-linux":{{"path":"{jar_rel}","sha1":"0","size":1,"url":"https://e/n.jar"}},"natives-osx":{{"path":"{jar_rel}","sha1":"0","size":1,"url":"https://e/n.jar"}},"natives-windows":{{"path":"{jar_rel}","sha1":"0","size":1,"url":"https://e/n.jar"}}}}}},
                    "natives":{{"linux":"natives-linux","osx":"natives-osx","windows":"natives-windows"}}
                }}]
            }}"#
        ))
        .unwrap();
        let env = RuleEnv { arch: std::env::consts::ARCH, custom_resolution: false };
        let id = "0f8fad5b-d9cb-469f-a165-70867728950e";
        prepare_natives(&paths, id, &version, env).unwrap();
        let extracted = paths.instance_natives_dir(id).join("liblwjgl.so");
        assert_eq!(fs::read(&extracted).unwrap(), b"v1");

        // Warm launch: stamp matches, so existing extracted file is left untouched.
        fs::write(&extracted, b"sentinel").unwrap();
        prepare_natives(&paths, id, &version, env).unwrap();
        assert_eq!(fs::read(&extracted).unwrap(), b"sentinel");

        // Changing jar size/contents invalidates stamp and re-extracts fresh copy.
        write_jar(b"version-2-updated");
        prepare_natives(&paths, id, &version, env).unwrap();
        assert_eq!(fs::read(&extracted).unwrap(), b"version-2-updated");
    }
}
