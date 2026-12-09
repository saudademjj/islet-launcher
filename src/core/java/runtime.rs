use crate::core::download::{DownloadProgress, DownloadTask, download_all};
use crate::core::error::{AppError, AppResult};
use crate::core::java::detect::{self, JavaInstallation};
use crate::core::paths::AppPaths;
use crate::core::platform;
use crate::core::settings::DownloadSource;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use tokio_util::sync::CancellationToken;

pub type JavaProgress = Arc<dyn Fn(&str, u64, u64) + Send + Sync>;
#[path = "sources.rs"]
mod sources;

/// A Java for `major` running as `arch` (the game's architecture, see
/// `game_arch`): the chosen path, a runtime the launcher keeps, one found on
/// the machine, or a fresh download.
pub async fn ensure_java(
    client: &reqwest::Client,
    paths: &AppPaths,
    major: u32,
    override_path: Option<&str>,
    arch: &str,
    cancel: &CancellationToken,
    report: Option<JavaProgress>,
) -> AppResult<JavaInstallation> {
    ensure_java_with_source(client, paths, major, override_path, arch, cancel, report, DownloadSource::Bmclapi).await
}

#[derive(serde::Serialize, serde::Deserialize)]
struct RuntimeStamp {
    relative: PathBuf,
    bytes: u64,
    modified_ms: i64,
    java: JavaInstallation,
}

fn read_runtime_stamp(root: &Path) -> Option<JavaInstallation> {
    let raw = std::fs::read(root.join(".complete")).ok()?;
    let mut stamp: RuntimeStamp = serde_json::from_slice(&raw).ok()?;
    if stamp.relative.as_os_str().is_empty()
        || !stamp.relative.components().all(|p| matches!(p, std::path::Component::Normal(_))) {
        return None;
    }
    let binary = std::fs::canonicalize(root.join(&stamp.relative)).ok()?;
    if !binary.starts_with(std::fs::canonicalize(root).ok()?) || binary.file_name()? != platform::java_executable() {
        return None;
    }
    let (bytes, modified_ms) = detect::file_stamp(&binary)?;
    if bytes != stamp.bytes || modified_ms != stamp.modified_ms {
        return None;
    }
    stamp.java.path = platform::simplify_verbatim(&binary.to_string_lossy()).to_owned();
    Some(stamp.java)
}

fn write_runtime_stamp(root: &Path, relative: &Path, java: &JavaInstallation) -> AppResult<()> {
    let binary = root.join(relative);
    if let Some((bytes, modified_ms)) = detect::file_stamp(&binary) {
        let stamp = RuntimeStamp {
            relative: relative.to_path_buf(),
            bytes,
            modified_ms,
            java: java.clone(),
        };
        if let Ok(encoded) = serde_json::to_vec(&stamp) {
            std::fs::write(root.join(".complete"), encoded)?;
            return Ok(());
        }
    }
    std::fs::write(root.join(".complete"), b"1")?;
    Ok(())
}

/// Checks for an already-installed Java (explicit override, launcher-managed
/// runtime, or system installation) without creating an HTTP client.
pub async fn find_installed_java(
    paths: &AppPaths,
    major: u32,
    override_path: Option<&str>,
    arch: &str,
    cancel: &CancellationToken,
) -> AppResult<Option<JavaInstallation>> {
    check_cancel(cancel)?;
    if !platform::can_run_arch(arch) {
        let message = if cfg!(target_os = "macos") {
            crate::core::i18n::pick(
                "这个版本的游戏只有 Intel 版的本地库，需要用 Rosetta 2 运行。请在「终端」里运行 softwareupdate --install-rosetta 安装后再试。",
                "This game version has Intel-only native libraries and needs Rosetta 2. Run softwareupdate --install-rosetta in Terminal, then try again.",
            )
        } else {
            crate::core::i18n::pick(
                "当前版本的 Minecraft 官方 Linux 本地库仅提供 x86_64 版本，当前 ARM64 系统未检测到 box64 或 qemu-user-binfmt 转译环境，请安装后重试。",
                "Official Minecraft Linux native libraries only ship for x86_64, and no x86_64 translator (box64 or qemu-user-binfmt) was detected on this ARM64 system. Install one and try again.",
            )
        };
        return Err(AppError::new("rosetta", message));
    }
    let arch = platform::normalize_arch(arch).to_string();
    if let Some(path) = override_path.filter(|p| *p != "auto") {
        let paths = paths.clone();
        let path = PathBuf::from(path);
        let java = tokio::task::spawn_blocking(move || detect::trusted_override(&paths, &path).map(|binary| detect::inspect(&binary)))
            .await
            .map_err(|err| AppError::detail("java_path", crate::core::i18n::pick("检测 Java 失败。", "Couldn't check Java."), err.to_string()))??
            .ok_or_else(|| {
                AppError::new(
                    "java_path",
                    crate::core::i18n::pick("Java 路径无效；请选择 bin/java.exe，或清空路径使用自动管理。", "Invalid Java path; choose bin/java.exe, or clear the path to let the launcher manage Java."),
                )
            })?;
        // A path chosen by the user (or set by a crash fix) is explicit: allow
        // a newer major that still satisfies the game's minimum. Automatic
        // runtime selection below keeps the exact-match rule.
        validate_explicit_for(&java, major, &arch)?;
        return Ok(Some(java));
    }
    let root = paths.java_dir("adoptium", major, platform::adoptium_arch_for(&arch));
    if root.join(".complete").is_file() {
        let root_check = root.clone();
        let wanted_arch = arch.clone();
        let cached = tokio::task::spawn_blocking(move || {
            if let Some(java) = read_runtime_stamp(&root_check)
                && validate_for(&java, major, &wanted_arch).is_ok()
            {
                return Some(java);
            }
            let binary = find_java_binary(&root_check)?;
            let java = detect::inspect(&binary)?;
            if validate_for(&java, major, &wanted_arch).is_ok() {
                if let Ok(rel) = binary.strip_prefix(&root_check) {
                    let _ = write_runtime_stamp(&root_check, rel, &java);
                }
                return Some(java);
            }
            None
        })
        .await
        .ok()
        .flatten();
        if let Some(java) = cached {
            return Ok(Some(java));
        }
    }
    let wanted = arch.clone();
    let detected = tokio::task::spawn_blocking(move || detect::find_for_major(major, &wanted))
        .await
        .map_err(|err| AppError::detail("java_detect", crate::core::i18n::pick("检测 Java 失败。", "Couldn't check Java."), err.to_string()))?;
    Ok(detected)
}

#[allow(clippy::too_many_arguments)]
pub async fn ensure_java_with_source(
    client: &reqwest::Client,
    paths: &AppPaths,
    major: u32,
    override_path: Option<&str>,
    arch: &str,
    cancel: &CancellationToken,
    report: Option<JavaProgress>,
    source: DownloadSource,
) -> AppResult<JavaInstallation> {
    if let Some(java) = find_installed_java(paths, major, override_path, arch, cancel).await? {
        return Ok(java);
    }
    let arch = platform::normalize_arch(arch).to_string();
    let root = paths.java_dir("adoptium", major, platform::adoptium_arch_for(&arch));
    if let Some(report) = &report {
        report(crate::core::i18n::pick("查询运行时", "Looking up the runtime"), 0, 0);
    }
    let package = sources::resolve(client, major, &arch, source, cancel).await?;
    let archive = match download_package(client, paths, &package, major, &arch, source, cancel, &report).await {
        Ok(archive) => archive,
        Err(error) if source == DownloadSource::Bmclapi && error.code() != "cancelled" => {
            // The API can be ahead of the mirrors. Use the mirror's own
            // release metadata rather than removing checks or mixing files.
            tracing::warn!(major, "Java package unavailable; trying the domestic release catalogue");
            let package = sources::mirror_package(client, major, &arch, cancel).await?;
            download_package(client, paths, &package, major, &arch, source, cancel, &report).await?
        }
        Err(error) => return Err(error),
    };
    check_cancel(cancel)?;
    if let Some(report) = &report {
        report(crate::core::i18n::pick("解压并校验运行时", "Unpacking and verifying the runtime"), 0, 0);
    }
    let stage = root.with_file_name(format!(".install-{}", uuid::Uuid::new_v4()));
    let source = archive.clone();
    let destination = stage.clone();
    let token = cancel.clone();
    let extracted =
        tokio::task::spawn_blocking(move || extract_archive(&source, &destination, &token))
            .await
            .map_err(|err| AppError::detail("java_extract", crate::core::i18n::pick("解压运行时失败。", "Couldn't unpack the runtime."), err.to_string()))?;
    if let Err(error) = extracted {
        let _ = std::fs::remove_dir_all(&stage);
        return Err(error);
    }
    let prepared = (|| -> AppResult<PathBuf> {
        check_cancel(cancel)?;
        let java_binary = find_java_binary(&stage)
            .ok_or_else(|| AppError::new("java_extract", crate::core::i18n::pick("运行时中缺少 Java 可执行文件。", "The runtime has no Java executable.")))?;
        let java = detect::inspect(&java_binary)
            .ok_or_else(|| AppError::new("java_extract", crate::core::i18n::pick("下载的 Java 无法在本机运行。", "The downloaded Java can't run on this computer.")))?;
        validate_for(&java, major, &arch)?;
        let relative = java_binary
            .strip_prefix(&stage)
            .map_err(|_| AppError::new("java_path", crate::core::i18n::pick("Java 路径异常。", "Unexpected Java path.")))?
            .to_path_buf();
        write_runtime_stamp(&stage, &relative, &java)?;
        Ok(relative)
    })();
    let relative = match prepared {
        Ok(p) => p,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&stage);
            return Err(e);
        }
    };
    let previous = root.with_file_name(format!(".previous-{}", uuid::Uuid::new_v4()));
    let had_previous = root.exists();
    if had_previous
        && let Err(error) = std::fs::rename(&root, &previous) {
            let _ = std::fs::remove_dir_all(&stage);
            return Err(error.into());
        }
    if let Err(error) = std::fs::rename(&stage, &root) {
        if had_previous {
            let _ = std::fs::rename(&previous, &root);
        }
        let _ = std::fs::remove_dir_all(&stage);
        return Err(error.into());
    }
    if had_previous {
        let _ = std::fs::remove_dir_all(previous);
    }
    let _ = std::fs::remove_file(archive);
    detect::inspect(&root.join(relative))
        .ok_or_else(|| AppError::new("java_path", crate::core::i18n::pick("无法读取安装后的 Java。", "Couldn't read the installed Java.")))
}

/// A Linux Java runtime for another computer, such as a server host:
/// its archive name, SHA-256 and where to get it, best source first.
#[derive(Debug, Clone)]
pub struct LinuxRuntime {
    pub name: String,
    pub sha256: String,
    pub urls: Vec<String>,
    pub size: Option<u64>,
}

pub async fn linux_runtime(client: &reqwest::Client, major: u32, arch: &str, source: DownloadSource, cancel: &CancellationToken) -> AppResult<LinuxRuntime> {
    let package = sources::resolve_for(client, major, arch, "linux", source, cancel).await?;
    let urls = sources::download_urls_for(&package, major, arch, "linux", source);
    Ok(LinuxRuntime { name: package.name, sha256: package.checksum, urls, size: package.size })
}

/// Downloads that runtime here, checked against its SHA-256, for hosts that
/// can't fetch it themselves.
pub async fn download_linux_runtime(client: &reqwest::Client, paths: &AppPaths, runtime: &LinuxRuntime, cancel: &CancellationToken) -> AppResult<PathBuf> {
    let archive = paths.java.join("downloads").join(safe_archive_path(&runtime.name)?);
    let mut urls = runtime.urls.clone();
    let task = DownloadTask::new(crate::core::i18n::pick("Java 运行时", "Java runtime"), urls.remove(0), urls, archive.clone(), None, runtime.size)
        .with_sha256(runtime.sha256.clone())
        .with_min_speed(64 * 1024);
    let progress = Arc::new(DownloadProgress::new(std::slice::from_ref(&task)));
    download_all(vec![task], client.clone(), 1, cancel.clone(), progress).await?;
    Ok(archive)
}

#[allow(clippy::too_many_arguments)]
async fn download_package(
    client: &reqwest::Client,
    paths: &AppPaths,
    package: &sources::Package,
    major: u32,
    arch: &str,
    source: DownloadSource,
    cancel: &CancellationToken,
    report: &Option<JavaProgress>,
) -> AppResult<PathBuf> {
    let archive = paths.java.join("downloads").join(safe_archive_path(&package.name)?);
    let mut urls = sources::download_urls(package, major, arch, source);
    let task = DownloadTask::new(
        crate::core::i18n::pick("Java 运行时", "Java runtime"),
        urls.remove(0), urls, archive.clone(), None, package.size,
    ).with_sha256(package.checksum.clone()).with_min_speed(64 * 1024);
    let progress = Arc::new(DownloadProgress::new(std::slice::from_ref(&task)));
    let download = download_all(
        vec![task],
        client.clone(),
        1,
        cancel.clone(),
        progress.clone(),
    );
    tokio::pin!(download);
    let mut interval = tokio::time::interval(Duration::from_millis(200));
    loop {
        tokio::select! {
            result = &mut download => { result?; break; },
            _ = interval.tick() => { if let Some(report) = report { let p = progress.snapshot(); report(crate::core::i18n::pick("下载运行时", "Downloading the runtime"), p.bytes_done, p.bytes_total); } }
        }
    }
    Ok(archive)
}

/// Exact match used by the managed/detected automatic runtime cache. Keep this
/// strict so an accidental cache hit cannot substitute a different major.
pub fn validate(java: &JavaInstallation, major: u32) -> AppResult<()> {
    validate_for(java, major, std::env::consts::ARCH)
}

pub fn validate_for(java: &JavaInstallation, major: u32, arch: &str) -> AppResult<()> {
    if java.major != major {
        return Err(AppError::new(
            "java_version",
            crate::tr!("该游戏需要 Java {major}，当前选择为 Java {}。请把这个世界的 Java 改回自动匹配。", "This game needs Java {major}, but Java {} is chosen. Clear the world's Java path to choose automatically.",
                java.major
            ),
        ));
    }
    validate_arch(java, arch)
}

/// Rule for a Java path the user explicitly selected (or a crash fix saved):
/// the selected major must meet the game's minimum, but a newer major is
/// allowed. Crash fixes use this path because a downloaded runtime can be
/// newer than the version recorded in old game metadata.
pub fn validate_explicit(java: &JavaInstallation, required: u32) -> AppResult<()> {
    validate_explicit_for(java, required, std::env::consts::ARCH)
}

pub fn validate_explicit_for(java: &JavaInstallation, required: u32, arch: &str) -> AppResult<()> {
    if java.major < required {
        return Err(AppError::new(
            "java_version",
            crate::tr!("该游戏至少需要 Java {required}，当前选择为 Java {}。请选择 Java {required} 或更高版本。", "This game needs Java {required} or later, but Java {} is chosen. Choose Java {required} or newer.",
                java.major
            ),
        ));
    }
    validate_arch(java, arch)
}

fn validate_arch(java: &JavaInstallation, arch: &str) -> AppResult<()> {
    if !detect::same_arch(&java.arch, arch) {
        let hint = if platform::normalize_arch(arch) == "x86_64" && platform::normalize_arch(std::env::consts::ARCH) == "aarch64" {
            if cfg!(target_os = "macos") {
                crate::core::i18n::pick("这个版本要用 Intel（x86_64）版 Java 经 Rosetta 2 运行，请清空 Java 路径让启动器自动下载。", "This version runs with an Intel (x86_64) Java under Rosetta 2; clear the Java path so the launcher downloads one.")
            } else if cfg!(target_os = "windows") {
                crate::core::i18n::pick("这个版本要用 x86_64 版 Java 经 Windows x64 模拟运行，请清空 Java 路径让启动器自动下载。", "This version runs with an x86_64 Java under Windows x64 emulation; clear the Java path so the launcher downloads one.")
            } else {
                crate::core::i18n::pick("这个版本要用 x86_64 版 Java 经转译环境运行，请清空 Java 路径让启动器自动下载。", "This version runs with an x86_64 Java under x86_64 emulation; clear the Java path so the launcher downloads one.")
            }
        } else {
            crate::core::i18n::pick("请选择相同架构的 Java，或清空路径让启动器自动选择。", "Choose a Java of the same architecture, or clear the path to choose automatically.")
        };
        return Err(AppError::new(
            "java_arch",
            crate::tr!("Java 架构 {} 与游戏需要的 {} 不匹配。{hint}", "Java architecture {} doesn't match the {} the game needs. {hint}", java.arch, platform::normalize_arch(arch)),
        ));
    }
    Ok(())
}

/// Validate an archive path for restoring the launcher's own backups or saves
/// on the current host: strips leading `./`, always blocks path traversal
/// (`..`), roots/drives/UNC, NUL, and control chars; on Windows also enforces
/// Windows filename restrictions.
pub fn safe_local_archive_path(name: &str) -> AppResult<PathBuf> {
    let bad = || AppError::new("archive_path", crate::core::i18n::pick("压缩包包含不安全的路径。", "The archive has an unsafe path."));
    let normalized = name.replace('\\', "/");
    let mut stripped = normalized.as_str();
    while let Some(rest) = stripped.strip_prefix("./") {
        stripped = rest;
    }
    if stripped.starts_with('/') || stripped.contains('\0') {
        return Err(bad());
    }
    let trimmed = stripped.strip_suffix('/').unwrap_or(stripped);
    if trimmed.is_empty() {
        return Err(AppError::new("archive_path", crate::core::i18n::pick("压缩包路径为空。", "An archive path is empty.")));
    }
    // Reject Windows drive prefixes (e.g. `C:/...`) on every platform.
    let bytes = trimmed.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return Err(bad());
    }
    for part in trimmed.split('/') {
        if part.is_empty() || part == "." || part == ".." || part.bytes().any(|b| b < 0x20) {
            return Err(bad());
        }
        #[cfg(windows)]
        if part.ends_with(['.', ' '])
            || part.contains(['<', '>', ':', '"', '|', '?', '*'])
            || crate::core::util::is_windows_reserved_name(part)
        {
            return Err(bad());
        }
    }
    Ok(PathBuf::from(trimmed))
}

/// Resolves a relative symlink target lexically from `entry_parent` inside an
/// archive root, returning `None` if it is absolute, has a drive/UNC prefix,
/// contains NUL/control chars, or escapes above the archive root.
fn safe_relative_link_target(entry_parent: &Path, raw_target: &str) -> Option<PathBuf> {
    let normalized = raw_target.replace('\\', "/");
    if normalized.is_empty()
        || normalized.starts_with('/')
        || normalized.contains('\0')
        || normalized.bytes().any(|b| b < 0x20)
    {
        return None;
    }
    let bytes = normalized.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return None;
    }
    let mut depth: usize = entry_parent
        .components()
        .filter(|c| matches!(c, std::path::Component::Normal(_)))
        .count();
    for part in normalized.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                depth = depth.checked_sub(1)?;
            }
            _ => {
                depth += 1;
            }
        }
    }
    Some(PathBuf::from(normalized))
}

/// Validate using portable rules, including Windows drive prefixes, `.`/`..`
/// segments, empty `//` segments, trailing dots/spaces, control/illegal chars,
/// and Windows reserved device names (`CON`, `NUL`, `COM1`, etc.).
pub fn safe_archive_path(name: &str) -> AppResult<PathBuf> {
    let bad = || AppError::new("archive_path", crate::core::i18n::pick("压缩包包含不安全的路径。", "The archive has an unsafe path."));
    let normalized = name.replace('\\', "/");
    if normalized.starts_with('/') || normalized.contains(':') || normalized.contains('\0') {
        return Err(bad());
    }
    // ZIP directory entries carry a single trailing `/`.
    let trimmed = normalized.strip_suffix('/').unwrap_or(&normalized);
    if trimmed.is_empty() {
        return Err(AppError::new("archive_path", crate::core::i18n::pick("压缩包路径为空。", "An archive path is empty.")));
    }
    for part in trimmed.split('/') {
        if part.is_empty()
            || part == "."
            || part == ".."
            || part.ends_with(['.', ' '])
            || part.bytes().any(|b| b < 0x20)
            || part.contains(['<', '>', '"', '|', '?', '*'])
            || crate::core::util::is_windows_reserved_name(part)
        {
            return Err(bad());
        }
    }
    Ok(PathBuf::from(trimmed))
}

const MAX_RUNTIME_EXTRACT_BYTES: u64 = 2 * 1024 * 1024 * 1024;

fn extract_archive(archive: &Path, dest: &Path, cancel: &CancellationToken) -> AppResult<()> {
    use std::io::{BufReader, BufWriter, Read, Write};
    std::fs::create_dir_all(dest)?;
    let file = BufReader::with_capacity(64 * 1024, std::fs::File::open(archive)?);
    if archive.extension().is_some_and(|ext| ext == "zip") {
        let mut zip = zip::ZipArchive::new(file).map_err(|e| {
            AppError::detail("java_extract", crate::core::i18n::pick("无法读取 ZIP 运行时。", "Couldn't read the ZIP runtime."), e.to_string())
        })?;
        crate::core::util::extract_zip_filtered(
            &mut zip,
            dest,
            MAX_RUNTIME_EXTRACT_BYTES,
            "java_extract",
            "Java 运行时压缩包超出 2 GB 或包含符号链接。",
            "The Java runtime archive exceeds 2 GB or contains symbolic links.",
            |name| {
                check_cancel(cancel)?;
                Ok(Some(safe_archive_path(name)?))
            },
        )?;
    } else {
        let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(file));
        let mut total = 0u64;
        let mut buf = vec![0u8; 64 * 1024];
        for entry in tar.entries()? {
            check_cancel(cancel)?;
            let entry = entry?;
            let raw_path = entry.path()?.to_string_lossy().into_owned();
            let mut stripped = raw_path.as_str();
            while let Some(rest) = stripped.strip_prefix("./") {
                stripped = rest;
            }
            if entry.header().entry_type().is_dir() && (stripped.is_empty() || stripped == ".") {
                continue;
            }
            let relative = safe_archive_path(stripped)?;
            let target = dest.join(&relative);
            if entry.header().entry_type().is_symlink() {
                let link_raw = entry
                    .link_name()?
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let parent = relative.parent().unwrap_or(Path::new(""));
                let link_target = safe_relative_link_target(parent, &link_raw).ok_or_else(|| {
                    AppError::new(
                        "archive_path",
                        crate::core::i18n::pick("运行时压缩包包含越界符号链接。", "The runtime archive contains an escaping symbolic link."),
                    )
                })?;
                if let Some(p) = target.parent() {
                    std::fs::create_dir_all(p)?;
                }
                let _ = std::fs::remove_file(&target);
                #[cfg(unix)]
                std::os::unix::fs::symlink(&link_target, &target)?;
                #[cfg(not(unix))]
                let _ = &link_target;
                continue;
            }
            if entry.header().entry_type().is_hard_link() {
                let link_raw = entry
                    .link_name()?
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let mut link_stripped = link_raw.as_str();
                while let Some(rest) = link_stripped.strip_prefix("./") {
                    link_stripped = rest;
                }
                let link_rel = safe_archive_path(link_stripped)?;
                let link_src = dest.join(link_rel);
                if !std::fs::symlink_metadata(&link_src).is_ok_and(|m| m.file_type().is_file()) {
                    return Err(AppError::new(
                        "archive_path",
                        crate::core::i18n::pick("运行时压缩包包含无效硬链接。", "The runtime archive contains an invalid hard link."),
                    ));
                }
                if let Some(p) = target.parent() {
                    std::fs::create_dir_all(p)?;
                }
                let _ = std::fs::remove_file(&target);
                if std::fs::hard_link(&link_src, &target).is_err() {
                    std::fs::copy(&link_src, &target)?;
                }
                continue;
            }
            if entry.header().entry_type().is_dir() {
                std::fs::create_dir_all(&target)?;
                continue;
            }
            if !entry.header().entry_type().is_file() {
                continue;
            }
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let mode = entry.header().mode().ok();
            let remaining = MAX_RUNTIME_EXTRACT_BYTES.saturating_sub(total);
            let mut limited = entry.take(remaining.saturating_add(1));
            let mut out = BufWriter::with_capacity(64 * 1024, std::fs::File::create(&target)?);
            let mut copied = 0u64;
            loop {
                let n = limited.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                out.write_all(&buf[..n])?;
                copied = copied.saturating_add(n as u64);
            }
            out.flush()?;
            total = total.saturating_add(copied);
            if total > MAX_RUNTIME_EXTRACT_BYTES {
                let _ = std::fs::remove_file(&target);
                return Err(AppError::new("java_extract", crate::core::i18n::pick("Java 运行时压缩包超出 2 GB。", "The Java runtime archive exceeds 2 GB.")));
            }
            #[cfg(unix)]
            if let Some(mode) = mode {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(&target, std::fs::Permissions::from_mode(mode & 0o777));
            }
        }
    }
    Ok(())
}

fn find_java_binary(root: &Path) -> Option<PathBuf> {
    fn walk(root: &Path, depth: usize) -> Option<PathBuf> {
        if depth > 8 {
            return None;
        }
        for entry in std::fs::read_dir(root).ok()?.flatten() {
            let path = entry.path();
            if entry.file_type().ok()?.is_dir() {
                if let Some(java) = walk(&path, depth + 1) {
                    return Some(java);
                }
            } else if path
                .file_name()
                .is_some_and(|n| n == platform::java_executable())
                && path.parent()?.file_name().is_some_and(|n| n == "bin")
            {
                return Some(path);
            }
        }
        None
    }
    let binary = walk(root, 0)?;
    let canonical = std::fs::canonicalize(&binary).ok()?;
    (canonical.starts_with(std::fs::canonicalize(root).ok()?) && canonical.file_name()? == platform::java_executable())
        .then_some(binary)
}
fn cancelled() -> AppError {
    AppError::new("cancelled", crate::core::i18n::pick("操作已取消。", "Cancelled."))
}
fn check_cancel(token: &CancellationToken) -> AppResult<()> {
    if token.is_cancelled() {
        Err(cancelled())
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Opt-in Windows acceptance: the local CONNECT proxy rejects Adoptium
    /// and GitHub, so both metadata and archive must come from domestic hosts.
    #[tokio::test]
    #[ignore = "downloads and executes real Java runtimes; run explicitly on Windows"]
    async fn domestic_java_downloads_without_adoptium_or_github() {
        let proxy = std::env::var("MC_LAUNCHER_TEST_PROXY").expect("acceptance proxy");
        let client = reqwest::Client::builder().no_proxy().proxy(reqwest::Proxy::all(proxy).unwrap())
            .user_agent("Islet/acceptance").connect_timeout(Duration::from_secs(8))
            .read_timeout(Duration::from_secs(20)).build().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::from_root(dir.path()).unwrap();
        let cancel = CancellationToken::new();
        for major in [8, 17, 21, 25] {
            let started = std::time::Instant::now();
            let package = sources::resolve(&client, major, std::env::consts::ARCH, DownloadSource::Bmclapi, &cancel).await.unwrap();
            assert!(package.link.starts_with("https://mirrors.ustc.edu.cn/"));
            let archive = download_package(&client, &paths, &package, major, std::env::consts::ARCH, DownloadSource::Bmclapi, &cancel, &None).await.unwrap();
            let root = dir.path().join(format!("java-{major}"));
            extract_archive(&archive, &root, &cancel).unwrap();
            let java = detect::inspect(&find_java_binary(&root).unwrap()).unwrap();
            validate_for(&java, major, std::env::consts::ARCH).unwrap();
            println!("JAVA {major} PASS version={} arch={} elapsed={:?}", java.version, java.arch, started.elapsed());
        }
    }

    fn java(major: u32) -> JavaInstallation {
        JavaInstallation {
            path: format!("/java/{major}/bin/java"),
            version: format!("{major}.0.1"),
            major,
            arch: std::env::consts::ARCH.to_string(),
            vendor: "test".to_string(),
        }
    }

    #[test]
    fn explicit_java_may_be_newer_than_the_required_major() {
        assert!(validate_explicit(&java(21), 17).is_ok());
        assert!(validate_explicit(&java(21), 21).is_ok());
        assert!(validate_explicit(&java(17), 21).is_err());
    }

    #[test]
    fn automatic_runtime_validation_stays_exact() {
        assert!(validate(&java(21), 21).is_ok());
        assert!(validate(&java(21), 17).is_err());
        assert!(validate(&java(17), 21).is_err());
    }

    #[test]
    fn explicit_java_still_checks_architecture() {
        let mut wrong_arch = java(21);
        wrong_arch.arch = if std::env::consts::ARCH == "aarch64" {
            "x86_64".to_string()
        } else {
            "aarch64".to_string()
        };
        assert!(validate_explicit(&wrong_arch, 17).is_err());
    }

    #[test]
    fn rejects_traversal_for_both_platform_path_syntaxes() {
        for value in ["../evil", "..\\evil", "C:\\evil", "/evil", "a/../../evil"] {
            assert!(safe_archive_path(value).is_err(), "{value}");
        }
        assert_eq!(
            safe_archive_path("jdk/bin/java.exe").unwrap(),
            PathBuf::from("jdk/bin/java.exe")
        );
    }
    #[test]
    fn extracts_windows_jre_zip_in_isolated_directory() {
        use std::io::Write;
        let root = tempfile::tempdir().unwrap();
        let archive = root.path().join("jre.zip");
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&archive).unwrap());
        zip.start_file("jre/bin/java.exe", zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(b"test executable").unwrap();
        zip.finish().unwrap();
        let dest = root.path().join("extract");
        extract_archive(&archive, &dest, &CancellationToken::new()).unwrap();
        assert_eq!(
            std::fs::read(dest.join("jre/bin/java.exe")).unwrap(),
            b"test executable"
        );
    }

    #[cfg(unix)]
    #[test]
    fn tar_extract_allows_contained_relative_symlinks_and_rejects_escaping_ones() {
        let root = tempfile::tempdir().unwrap();
        let make_tar_gz = |path: &Path, symlink_target: &str| {
            let file = std::fs::File::create(path).unwrap();
            let enc = flate2::write::GzEncoder::new(file, flate2::Compression::fast());
            let mut builder = tar::Builder::new(enc);
            let data = b"license text";
            let mut hdr = tar::Header::new_gnu();
            hdr.set_size(data.len() as u64);
            hdr.set_mode(0o644);
            hdr.set_cksum();
            builder.append_data(&mut hdr, "jdk/legal/java.base/LICENSE", &data[..]).unwrap();

            let mut link_hdr = tar::Header::new_gnu();
            link_hdr.set_entry_type(tar::EntryType::Symlink);
            link_hdr.set_size(0);
            link_hdr.set_mode(0o777);
            builder.append_link(&mut link_hdr, "jdk/legal/java.logging/LICENSE", symlink_target).unwrap();
            builder.into_inner().unwrap().finish().unwrap();
        };

        let good = root.path().join("good.tar.gz");
        make_tar_gz(&good, "../java.base/LICENSE");
        let dest_good = root.path().join("out-good");
        extract_archive(&good, &dest_good, &CancellationToken::new()).unwrap();
        assert_eq!(
            std::fs::read(dest_good.join("jdk/legal/java.logging/LICENSE")).unwrap(),
            b"license text"
        );

        let escape = root.path().join("escape.tar.gz");
        make_tar_gz(&escape, "../../../../etc/passwd");
        assert!(extract_archive(&escape, &root.path().join("out-escape"), &CancellationToken::new()).is_err());

        let abs = root.path().join("abs.tar.gz");
        make_tar_gz(&abs, "/etc/passwd");
        assert!(extract_archive(&abs, &root.path().join("out-abs"), &CancellationToken::new()).is_err());
    }
}
