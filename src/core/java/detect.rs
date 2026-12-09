use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::core::error::{AppError, AppResult};
use crate::core::paths::AppPaths;
use crate::core::platform::{java_executable, normalize_arch, quiet_command, simplify_verbatim};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JavaInstallation {
    pub path: String,
    pub version: String,
    pub major: u32,
    pub arch: String,
    pub vendor: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct DiskJavaEntry {
    bytes: u64,
    modified_ms: i64,
    java: JavaInstallation,
}

type InspectCacheMap = HashMap<PathBuf, ((u64, i64), JavaInstallation)>;
static INSPECT_CACHE: LazyLock<Mutex<InspectCacheMap>> = LazyLock::new(Default::default);
static CACHE_PATH: LazyLock<Mutex<Option<PathBuf>>> = LazyLock::new(Default::default);
static PERSIST_LOCK: LazyLock<Mutex<()>> = LazyLock::new(Default::default);

/// Loads previously inspected JDK metadata from disk so cold restarts avoid
/// spawning every installed `java -version` process again.
pub fn init_disk_cache(path: PathBuf) {
    if let Ok(bytes) = std::fs::read(&path)
        && let Ok(entries) = serde_json::from_slice::<BTreeMap<String, DiskJavaEntry>>(&bytes)
    {
        let mut cache = INSPECT_CACHE.lock().unwrap_or_else(|e| e.into_inner());
        for (p, entry) in entries {
            cache.entry(PathBuf::from(p)).or_insert(((entry.bytes, entry.modified_ms), entry.java));
        }
    }
    *CACHE_PATH.lock().unwrap_or_else(|e| e.into_inner()) = Some(path);
}

fn persist_disk_cache() {
    let _guard = PERSIST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let Some(path) = CACHE_PATH.lock().unwrap_or_else(|e| e.into_inner()).clone() else {
        return;
    };
    let snapshot: BTreeMap<String, DiskJavaEntry> = INSPECT_CACHE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .map(|(p, ((bytes, modified_ms), java))| {
            (
                p.to_string_lossy().into_owned(),
                DiskJavaEntry { bytes: *bytes, modified_ms: *modified_ms, java: java.clone() },
            )
        })
        .collect();
    if let Ok(encoded) = serde_json::to_vec(&snapshot) {
        let _ = crate::core::util::atomic_write_cache(&path, &encoded);
    }
}

pub(crate) fn file_stamp(path: &Path) -> Option<(u64, i64)> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() {
        return None;
    }
    Some((meta.len(), crate::core::util::modified_ms(&meta)))
}

pub fn find_all() -> Vec<JavaInstallation> {
    find_all_in(&[], &[])
}

pub fn find_all_in(roots: &[PathBuf], explicit: &[PathBuf]) -> Vec<JavaInstallation> {
    let mut candidates = candidate_paths();
    for root in roots {
        let Ok(root) = std::fs::canonicalize(root) else { continue };
        let mut found = Vec::new();
        scan_jvms(&root, 7, &mut found);
        candidates.extend(found.into_iter().filter_map(|path| {
            let binary = canonical_java(&path).ok()?;
            binary.starts_with(&root).then_some(binary)
        }));
    }
    candidates.extend(explicit.iter().map(|p| resolve_binary(p)));
    let mut seen = HashSet::new();
    let mut unique = Vec::new();
    for candidate in candidates {
        let Ok(canonical) = canonical_java(&candidate) else {
            continue;
        };
        if seen.insert(canonical.clone()) {
            // The path is shown, saved and used to launch, so keep it free of
            // the Windows `\\?\` prefix that canonicalize adds.
            let path = canonical.to_str().map_or_else(
                || canonical.clone(),
                |p| PathBuf::from(simplify_verbatim(p)),
            );
            unique.push(path);
        }
    }
    let inspected: Vec<(Option<JavaInstallation>, bool)> =
        crate::core::util::par_map(&unique, 6, |_, path| inspect_inner(path, false));
    let dirty = inspected.iter().any(|(_, updated)| *updated);
    if dirty {
        persist_disk_cache();
    }
    let mut result: Vec<JavaInstallation> = inspected.into_iter().filter_map(|(java, _)| java).collect();
    result.sort_by(|a, b| a.major.cmp(&b.major).then_with(|| a.path.cmp(&b.path)));
    result
}

pub fn find_for_major(major: u32, arch: &str) -> Option<JavaInstallation> {
    find_all()
        .into_iter()
        .find(|java| java.major == major && same_arch(&java.arch, arch))
}

pub fn same_arch(a: &str, b: &str) -> bool {
    normalize_arch(a) == normalize_arch(b)
}

pub fn resolve_binary(path: &Path) -> PathBuf {
    if path.is_dir() {
        let direct = path.join(java_executable());
        if direct.is_file() {
            return direct;
        }
        return path.join("bin").join(java_executable());
    }
    if path
        .file_name()
        .is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case("javaw.exe"))
    {
        return path.with_file_name("java.exe");
    }
    path.to_path_buf()
}

fn invalid_custom_java() -> AppError {
    AppError::new("java_path", crate::core::i18n::pick(
        "请选择可信 Java 安装中的 java 程序。自定义运行时须通过「选择」授权。",
        "Choose the java executable from a trusted installation. Use the file chooser to approve a custom runtime.",
    ))
}

/// Resolve both the input and its links before making a trust decision or probing it.
fn canonical_java(path: &Path) -> AppResult<PathBuf> {
    if !path.is_absolute() { return Err(invalid_custom_java()) }
    let resolved = std::fs::canonicalize(resolve_binary(path)).map_err(|_| invalid_custom_java())?;
    let name = resolved.file_name().and_then(|name| name.to_str()).ok_or_else(invalid_custom_java)?;
    if !name.eq_ignore_ascii_case(java_executable()) || !resolved.is_file() {
        return Err(invalid_custom_java());
    }
    Ok(resolved)
}

fn approval_file(paths: &AppPaths, canonical: &Path) -> PathBuf {
    use sha2::{Digest, Sha256};
    let key = Sha256::digest(canonical.as_os_str().as_encoded_bytes());
    paths.root.join("trusted-java").join(hex::encode(key))
}

/// Records a runtime from a file or directory the user selected in a native dialog.
pub fn approve_selected(paths: &AppPaths, path: &Path) -> AppResult<PathBuf> {
    let binary = canonical_java(path)?;
    crate::core::util::atomic_write(&approval_file(paths, &binary), crate::core::util::file_sha256(&binary)?.as_bytes())?;
    Ok(PathBuf::from(simplify_verbatim(binary.to_str().ok_or_else(invalid_custom_java)?)))
}

fn has_approval(paths: &AppPaths, binary: &Path) -> bool {
    std::fs::read_to_string(approval_file(paths, binary)).ok()
        .is_some_and(|digest| crate::core::util::file_sha256(binary).is_ok_and(|actual| actual == digest))
}

pub fn trusted_override(paths: &AppPaths, path: &Path) -> AppResult<PathBuf> {
    let binary = canonical_java(path)?;
    let managed = std::fs::canonicalize(&paths.java).is_ok_and(|root| binary.starts_with(root))
        && binary.parent().and_then(Path::file_name).is_some_and(|name| name == "bin");
    if managed || has_approval(paths, &binary)
        || candidate_paths().iter().any(|p| std::fs::canonicalize(p).is_ok_and(|p| p == binary))
    {
        Ok(binary)
    } else {
        Err(invalid_custom_java())
    }
}

pub(crate) fn approved_custom(paths: &AppPaths, path: &Path) -> Option<PathBuf> {
    let binary = canonical_java(path).ok()?;
    has_approval(paths, &binary).then_some(binary)
}

pub(crate) fn validate_setting(paths: &AppPaths, value: Option<&str>) -> AppResult<()> {
    if let Some(path) = value.map(str::trim).filter(|s| !s.is_empty() && *s != "auto") {
        trusted_override(paths, Path::new(path))?;
    }
    Ok(())
}

pub fn inspect(java_binary: &Path) -> Option<JavaInstallation> {
    inspect_inner(java_binary, true).0
}

fn inspect_inner(java_binary: &Path, persist: bool) -> (Option<JavaInstallation>, bool) {
    let resolved = resolve_binary(java_binary);
    let java_binary = resolved.as_path();
    let Some(stamp) = file_stamp(java_binary) else {
        return (None, false);
    };
    if let Some((cached_stamp, cached)) = INSPECT_CACHE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(&resolved)
        && *cached_stamp == stamp
    {
        let mut cached = cached.clone();
        cached.path = simplify_verbatim(&java_binary.to_string_lossy()).to_owned();
        return (Some(cached), false);
    }
    let Ok(mut child) = quiet_command(java_binary)
        .args(["-XshowSettings:properties", "-version"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    else {
        return (None, false);
    };
    // Windows pipes buffer only a few KiB and -XshowSettings prints the whole
    // PATH, so read both streams while waiting rather than after exit.
    let stdout = child.stdout.take().map(drain);
    let stderr = child.stderr.take().map(drain);
    let deadline = Instant::now() + Duration::from_secs(4);
    let mut delay_ms = 2u64;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {}
            Err(_) => return (None, false),
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return (None, false);
        }
        std::thread::sleep(Duration::from_millis(delay_ms));
        delay_ms = (delay_ms * 2).min(20);
    };
    if !status.success() {
        return (None, false);
    }
    let collect = |reader: Option<std::thread::JoinHandle<Vec<u8>>>| {
        reader
            .and_then(|handle| handle.join().ok())
            .unwrap_or_default()
    };
    let text = format!(
        "{}\n{}",
        String::from_utf8_lossy(&collect(stdout)),
        String::from_utf8_lossy(&collect(stderr))
    );
    let Some(found) = parse_properties(java_binary, &text) else {
        return (None, false);
    };
    INSPECT_CACHE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(resolved, (stamp, found.clone()));
    if persist {
        persist_disk_cache();
    }
    (Some(found), true)
}

fn drain(mut stream: impl std::io::Read + Send + 'static) -> std::thread::JoinHandle<Vec<u8>> {
    const MAX_CAPTURE: usize = 2 * 1024 * 1024;
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let mut buf = [0u8; 8192];
        loop {
            match stream.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    let room = MAX_CAPTURE.saturating_sub(bytes.len());
                    if room > 0 {
                        bytes.extend_from_slice(&buf[..n.min(room)]);
                    }
                }
            }
        }
        bytes
    })
}

fn parse_properties(path: &Path, text: &str) -> Option<JavaInstallation> {
    let get = |key: &str| {
        text.lines().find_map(|line| {
            let (name, value) = line.split_once('=')?;
            (name.trim() == key).then(|| value.trim().to_string())
        })
    };
    let version = get("java.version")?;
    let specification = get("java.specification.version").unwrap_or_else(|| version.clone());
    let major = parse_major(&specification)?;
    Some(JavaInstallation {
        path: simplify_verbatim(&path.to_string_lossy()).to_owned(),
        version,
        major,
        arch: normalize_arch(&get("os.arch")?).to_string(),
        vendor: get("java.vendor").unwrap_or_default(),
    })
}

fn parse_major(value: &str) -> Option<u32> {
    value
        .trim()
        .strip_prefix("1.")
        .unwrap_or(value.trim())
        .split(['.', '-', '+'])
        .next()?
        .parse()
        .ok()
}

fn scan_jvms(root: &Path, depth: usize, candidates: &mut Vec<PathBuf>) {
    if depth == 0 {
        return;
    }
    let bin = root.join("bin").join(java_executable());
    let bundle = root.join("Contents/Home/bin").join(java_executable());
    let found_bin = bin.is_file();
    let found_bundle = bundle.is_file();
    if found_bin {
        candidates.push(bin);
    }
    if found_bundle {
        candidates.push(bundle);
    }
    // Once a directory is already a JDK/JRE home, skip recursing into its
    // lib/, jmods/, legal/, include/, and conf/ trees.
    if found_bin || found_bundle {
        return;
    }
    if let Ok(entries) = std::fs::read_dir(root) {
        for entry in entries.flatten() {
            if entry.file_type().is_ok_and(|ty| ty.is_dir()) {
                scan_jvms(&entry.path(), depth - 1, candidates);
            }
        }
    }
}

fn candidate_paths() -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    for key in ["JAVA_HOME", "JDK_HOME"] {
        if let Some(root) = std::env::var_os(key) {
            candidates.push(PathBuf::from(root).join("bin").join(java_executable()));
        }
    }
    if let Some(path) = std::env::var_os("PATH") {
        candidates.extend(std::env::split_paths(&path).map(|p| p.join(java_executable())));
    }
    #[cfg(windows)]
    {
        for key in ["ProgramFiles", "ProgramW6432", "ProgramFiles(x86)"] {
            if let Some(root) = std::env::var_os(key) {
                let root = PathBuf::from(root);
                for vendor in [
                    "Java",
                    "Eclipse Adoptium",
                    "Eclipse Foundation",
                    "Microsoft",
                    "Amazon Corretto",
                    "Zulu",
                    "BellSoft",
                ] {
                    scan_jvms(&root.join(vendor), 3, &mut candidates);
                }
            }
        }
        if let Some(home) = std::env::var_os("USERPROFILE") {
            let home = PathBuf::from(home);
            scan_jvms(&home.join(".jdks"), 3, &mut candidates);
            scan_jvms(&home.join(".jabba/jdk"), 3, &mut candidates);
        }
        for key in ["APPDATA", "LOCALAPPDATA"] {
            if let Some(root) = std::env::var_os(key) {
                let root = PathBuf::from(root);
                for folder in [
                    ".minecraft/runtime",
                    "Programs/Eclipse Adoptium",
                    "Programs/Java",
                    "Programs/Microsoft",
                    "Packages/Microsoft.4297127D64EC6_8wekyb3d8bbwe/LocalCache/Local/runtime",
                ] {
                    scan_jvms(&root.join(folder), 6, &mut candidates);
                }
            }
        }
        for key in [
            r"HKLM\SOFTWARE\JavaSoft",
            r"HKLM\SOFTWARE\WOW6432Node\JavaSoft",
        ] {
            if let Ok(output) = quiet_command("reg.exe").args(["query", key, "/s"]).output() {
                for line in String::from_utf8_lossy(&output.stdout).lines() {
                    if line.trim_start().starts_with("JavaHome")
                        && let Some((_, value)) = line.split_once("REG_SZ")
                    {
                        candidates.push(PathBuf::from(value.trim()).join("bin/java.exe"));
                    }
                }
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        scan_jvms(
            Path::new("/Library/Java/JavaVirtualMachines"),
            3,
            &mut candidates,
        );
        if let Some(home) = std::env::var_os("HOME") {
            let home = PathBuf::from(home);
            scan_jvms(&home.join("Library/Java/JavaVirtualMachines"), 3, &mut candidates);
            scan_jvms(&home.join(".jdks"), 3, &mut candidates);
            scan_jvms(&home.join(".sdkman/candidates/java"), 3, &mut candidates);
        }
        for root in ["/opt/homebrew/opt", "/usr/local/opt"] {
            if let Ok(entries) = std::fs::read_dir(root) {
                for entry in entries
                    .flatten()
                    .filter(|e| e.file_name().to_string_lossy().starts_with("openjdk"))
                {
                    candidates.push(entry.path().join("bin/java"));
                }
            }
        }
    }
    #[cfg(target_os = "linux")]
    {
        scan_jvms(Path::new("/usr/lib/jvm"), 3, &mut candidates);
        scan_jvms(Path::new("/usr/lib64/jvm"), 3, &mut candidates);
        if let Some(home) = std::env::var_os("HOME") {
            let home = PathBuf::from(home);
            scan_jvms(&home.join(".jdks"), 3, &mut candidates);
            scan_jvms(&home.join(".sdkman/candidates/java"), 3, &mut candidates);
        }
    }
    candidates
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn custom_binary_needs_approval_bound_to_its_path_and_contents() {
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::from_root(dir.path().join("data")).unwrap();
        let java = dir.path().join(java_executable());
        std::fs::write(&java, b"runtime fixture").unwrap();
        assert!(trusted_override(&paths, &java).is_err());
        let chosen = approve_selected(&paths, &java).unwrap();
        assert_eq!(trusted_override(&paths, &chosen).unwrap(), std::fs::canonicalize(&java).unwrap());
        std::fs::write(&java, b"changed fixture").unwrap();
        assert!(approved_custom(&paths, &java).is_none());
        assert!(trusted_override(&paths, &java).is_err());
        let other = dir.path().join("other-program");
        std::fs::write(&other, b"fixture").unwrap();
        assert!(approve_selected(&paths, &other).is_err());
    }

    #[test]
    fn parses_windows_java_with_spaces_and_arch_alias() {
        let java = parse_properties(Path::new(r"C:\Program Files\Java\bin\java.exe"), "java.version = 21.0.4\njava.specification.version = 21\nos.arch = amd64\njava.vendor = Eclipse Adoptium").unwrap();
        assert_eq!(java.major, 21);
        assert_eq!(java.arch, "x86_64");
        assert!(java.path.contains("Program Files"));
        assert_eq!(parse_major("1.8.0_452"), Some(8));
        assert_eq!(parse_major("25-ea"), Some(25));
    }

    /// A probe whose output exceeds the pipe buffer must not stall until the
    /// timeout. Windows buffers are far smaller than this 300 KB, so a long
    /// PATH in `java.library.path` hits the same failure there.
    #[cfg(unix)]
    #[test]
    fn probe_with_output_larger_than_pipe_buffer_finishes() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let java = dir.path().join("java");
        std::fs::write(
            &java,
            "#!/bin/sh\nhead -c 300000 /dev/zero | tr '\\0' x >&2\nprintf '\\njava.version = 21.0.4\\njava.specification.version = 21\\nos.arch = aarch64\\n' >&2\n",
        )
        .unwrap();
        std::fs::set_permissions(&java, std::fs::Permissions::from_mode(0o755)).unwrap();
        let started = Instant::now();
        let found = inspect(&java).expect("probe should finish");
        assert_eq!(found.major, 21);
        assert!(started.elapsed() < Duration::from_secs(3));
    }

    #[cfg(unix)]
    #[test]
    fn inspect_caches_unchanged_binary_and_invalidates_on_change() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let java = dir.path().join("java");
        let counter = dir.path().join("runs");
        let script = |major: u32| {
            format!(
                "#!/bin/sh\necho x >> \"{}\"\nprintf 'java.version = {major}.0.1\\njava.specification.version = {major}\\nos.arch = x86_64\\n' >&2\n",
                counter.display()
            )
        };
        std::fs::write(&java, script(21)).unwrap();
        std::fs::set_permissions(&java, std::fs::Permissions::from_mode(0o755)).unwrap();

        assert_eq!(inspect(&java).unwrap().major, 21);
        assert_eq!(inspect(&java).unwrap().major, 21);
        assert_eq!(std::fs::read_to_string(&counter).unwrap().lines().count(), 1);

        // Changing size/content invalidates the cache and probes again.
        std::fs::write(&java, format!("{}# changed\n", script(17))).unwrap();
        std::fs::set_permissions(&java, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(inspect(&java).unwrap().major, 17);
        assert_eq!(std::fs::read_to_string(&counter).unwrap().lines().count(), 2);
    }
}
