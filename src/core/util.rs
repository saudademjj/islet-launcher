use std::collections::HashSet;
use std::fs;
use std::io::{BufWriter, Read, Seek, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::de::DeserializeOwned;
use uuid::Uuid;

use crate::core::error::{AppError, AppResult};

pub fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub(crate) fn file_sha256(path: &Path) -> AppResult<String> {
    use sha2::{Digest, Sha256};
    let mut file = fs::File::open(path)?;
    let mut hash = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 { break }
        hash.update(&buf[..n]);
    }
    Ok(hex::encode(hash.finalize()))
}

/// File modification time in Unix milliseconds, or `0` if unavailable.
pub fn modified_ms(meta: &fs::Metadata) -> i64 {
    meta.modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |elapsed| elapsed.as_millis() as i64)
}

/// Returns `true` for Windows reserved device names (`CON`, `NUL`, `COM1`, etc.),
/// including with any extension (`CON.jar`, `nul.txt`).
pub fn is_windows_reserved_name(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name).trim_end();
    if stem.len() == 3 {
        stem.eq_ignore_ascii_case("CON")
            || stem.eq_ignore_ascii_case("PRN")
            || stem.eq_ignore_ascii_case("AUX")
            || stem.eq_ignore_ascii_case("NUL")
    } else if stem.len() == 4 {
        let bytes = stem.as_bytes();
        let prefix_ok = bytes[..3].eq_ignore_ascii_case(b"COM") || bytes[..3].eq_ignore_ascii_case(b"LPT");
        prefix_ok && matches!(bytes[3], b'1'..=b'9')
    } else {
        false
    }
}

/// Validates a single child filename/folder name (no separators, traversal, NUL,
/// trailing dots/spaces, control chars, or Windows reserved names).
pub fn safe_child_name<'a>(name: &'a str, code: &'static str, err_zh: &'static str, err_en: &'static str) -> AppResult<&'a str> {
    let mut parts = Path::new(name).components();
    let single = matches!((parts.next(), parts.next()), (Some(Component::Normal(_)), None));
    let safe = single
        && !name.is_empty()
        && name.len() <= 240
        && !name.contains(['/', '\\', ':', '\0', '<', '>', '"', '|', '?', '*'])
        && !name.bytes().any(|b| b < 0x20)
        && !name.ends_with(['.', ' '])
        && !is_windows_reserved_name(name);
    if safe {
        Ok(name)
    } else {
        Err(AppError::new(code, crate::core::i18n::pick(err_zh, err_en)))
    }
}

/// Verifies that `root` and every path component down to `target` (when it exists)
/// is NOT a symbolic link, preventing symlink escape out of a trusted directory.
pub fn reject_symlinks_under(root: &Path, target: &Path) -> AppResult<()> {
    let relative = target.strip_prefix(root).map_err(|_| {
        AppError::new("unsafe_path", crate::core::i18n::pick("路径超出了允许的目录。", "Path escapes the allowed folder."))
    })?;
    fn check(path: &Path) -> AppResult<()> {
        let meta = match fs::symlink_metadata(path) {
            Ok(meta) => meta,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(e.into()),
        };
        #[cfg(windows)]
        let link = {
            use std::os::windows::fs::MetadataExt;
            use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
            meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
        };
        #[cfg(not(windows))]
        let link = meta.file_type().is_symlink();
        if link {
            return Err(AppError::new("unsafe_path", crate::core::i18n::pick("不允许符号链接路径。", "Symbolic links aren't allowed here.")));
        }
        Ok(())
    }
    check(root)?;
    let mut current = root.to_path_buf();
    for component in relative.components() {
        match component {
            Component::Normal(part) => {
                current.push(part);
                check(&current)?;
            }
            _ => {
                return Err(AppError::new("unsafe_path", crate::core::i18n::pick("路径包含非法段。", "Path contains an invalid segment.")));
            }
        }
    }
    Ok(())
}

/// Recursively copies `from` into `to`, refusing symlinks in both source and destination.
pub fn copy_tree(from: &Path, to: &Path) -> AppResult<()> {
    if !from.exists() {
        return Ok(());
    }
    if fs::symlink_metadata(from)?.file_type().is_symlink() {
        return Err(AppError::new("unsafe_path", crate::core::i18n::pick("不允许复制符号链接。", "Symbolic links aren't allowed here.")));
    }
    if let Ok(meta) = fs::symlink_metadata(to)
        && meta.file_type().is_symlink()
    {
        return Err(AppError::new("unsafe_path", crate::core::i18n::pick("目标路径是符号链接，已拒绝写入。", "Refused to write through a symbolic link.")));
    }
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        if kind.is_symlink() {
            continue;
        }
        let target = to.join(entry.file_name());
        if let Ok(meta) = fs::symlink_metadata(&target)
            && meta.file_type().is_symlink()
        {
            return Err(AppError::new("unsafe_path", crate::core::i18n::pick("目标路径是符号链接，已拒绝覆盖。", "Refused to overwrite a symbolic link.")));
        }
        if kind.is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else if kind.is_file() {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

/// Bounded parallel map over a slice using lock-free per-worker output buckets.
pub fn par_map<T, R, F>(items: &[T], max_workers: usize, f: F) -> Vec<R>
where
    T: Sync,
    R: Send,
    F: Fn(usize, &T) -> R + Sync,
{
    if items.len() <= 2 {
        return items.iter().enumerate().map(|(i, item)| f(i, item)).collect();
    }
    let workers = std::thread::available_parallelism()
        .map_or(4, |n| n.get().clamp(2, max_workers.max(2)))
        .min(items.len());
    let next = AtomicUsize::new(0);
    let buckets: Vec<Vec<R>> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..workers)
            .map(|_| {
                let next = &next;
                let f = &f;
                scope.spawn(move || {
                    let mut local = Vec::new();
                    loop {
                        let idx = next.fetch_add(1, Ordering::Relaxed);
                        let Some(item) = items.get(idx) else {
                            break;
                        };
                        local.push(f(idx, item));
                    }
                    local
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().expect("par_map worker panicked"))
            .collect()
    });
    let mut out = Vec::with_capacity(items.len());
    for bucket in buckets {
        out.extend(bucket);
    }
    out
}

/// Bounded parallel fallible map over a slice using lock-free per-worker output buckets.
pub fn par_try_map<T, R, F>(items: &[T], max_workers: usize, f: F) -> AppResult<Vec<R>>
where
    T: Sync,
    R: Send,
    F: Fn(usize, &T) -> AppResult<R> + Sync,
{
    if items.len() <= 2 {
        let mut out = Vec::with_capacity(items.len());
        for (i, item) in items.iter().enumerate() {
            out.push(f(i, item)?);
        }
        return Ok(out);
    }
    let workers = std::thread::available_parallelism()
        .map_or(4, |n| n.get().clamp(2, max_workers.max(2)))
        .min(items.len());
    let next = AtomicUsize::new(0);
    let buckets: Vec<AppResult<Vec<R>>> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..workers)
            .map(|_| {
                let next = &next;
                let f = &f;
                scope.spawn(move || -> AppResult<Vec<R>> {
                    let mut local = Vec::new();
                    loop {
                        let idx = next.fetch_add(1, Ordering::Relaxed);
                        let Some(item) = items.get(idx) else {
                            break;
                        };
                        local.push(f(idx, item)?);
                    }
                    Ok(local)
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().expect("par_try_map worker panicked"))
            .collect()
    });
    let mut out = Vec::with_capacity(items.len());
    for bucket in buckets {
        out.extend(bucket?);
    }
    Ok(out)
}

/// Extracts ZIP entries selected by `select` into `dest_root`, enforcing actual
/// decompressed byte bounds (`max_bytes`) via `.take()` so forged ZIP headers
/// cannot cause zip-bomb disk exhaustion, and rejecting symlinks & unsafe paths.
pub fn extract_zip_filtered<R, F>(
    zip: &mut zip::ZipArchive<R>,
    dest_root: &Path,
    max_bytes: u64,
    code: &'static str,
    too_large_zh: &'static str,
    too_large_en: &'static str,
    mut select: F,
) -> AppResult<u64>
where
    R: Read + Seek,
    F: FnMut(&str) -> AppResult<Option<PathBuf>>,
{
    check_zip_entry_count(zip.len(), code)?;
    reject_symlinks_under(dest_root, dest_root)?;
    fs::create_dir_all(dest_root)?;
    // Reserve 20% of currently available space. The fixed cap still applies.
    let free = fs2::available_space(dest_root)?;
    let max_bytes = max_bytes.min(free - free.div_ceil(5));
    let mut created_dirs: HashSet<PathBuf> = HashSet::new();
    created_dirs.insert(dest_root.to_path_buf());
    let mut buf = vec![0u8; 64 * 1024];
    let mut total = 0u64;
    let map_zip = |e: zip::result::ZipError| {
        AppError::detail(code, crate::core::i18n::pick("无法读取压缩包。", "Couldn't read the archive."), e.to_string())
    };
    for i in 0..zip.len() {
        let entry = zip.by_index(i).map_err(map_zip)?;
        let entry_name = entry.name().map_err(map_zip)?;
        let mut normalized: &str = entry_name.as_ref();
        while let Some(rest) = normalized.strip_prefix("./").or_else(|| normalized.strip_prefix(".\\")) {
            normalized = rest;
        }
        if entry.is_dir() && (normalized.is_empty() || normalized == ".") {
            continue;
        }
        let Some(relative) = select(normalized)? else {
            continue;
        };
        if entry.unix_mode().is_some_and(|m| m & 0o170000 == 0o120000)
            || entry.size() > max_bytes.saturating_sub(total)
        {
            return Err(AppError::new(code, crate::core::i18n::pick(too_large_zh, too_large_en)));
        }
        // Stripping an archive prefix can map its directory entry to the root.
        if entry.is_dir() && relative.as_os_str().is_empty() {
            continue;
        }
        let name = relative.to_str().ok_or_else(|| AppError::new("archive_path", crate::core::i18n::pick("压缩包路径无效。", "Invalid archive path.")))?;
        let relative = crate::core::java::runtime::safe_local_archive_path(name)?;
        let dest = dest_root.join(relative);
        reject_symlinks_under(dest_root, &dest)?;
        if entry.is_dir() {
            if created_dirs.insert(dest.clone()) {
                fs::create_dir_all(&dest)?;
            }
            continue;
        }
        if let Some(parent) = dest.parent()
            && created_dirs.insert(parent.to_path_buf())
        {
            fs::create_dir_all(parent)?;
        }
        let remaining = max_bytes.saturating_sub(total);
        let mut limited = entry.take(remaining.saturating_add(1));
        // Replace complete files, including hard-linked destinations, without
        // opening an existing inode for writing.
        let mut tmp = tempfile::NamedTempFile::new_in(dest.parent().expect("entry has a parent"))?;
        let mut out = BufWriter::with_capacity(64 * 1024, tmp.as_file_mut());
        let mut copied = 0u64;
        loop {
            let n = limited.read(&mut buf)?;
            if n == 0 {
                break;
            }
            copied = copied.saturating_add(n as u64);
            if copied > remaining {
                return Err(AppError::new(code, crate::core::i18n::pick(too_large_zh, too_large_en)));
            }
            out.write_all(&buf[..n])?;
        }
        out.flush()?;
        drop(out);
        tmp.persist(&dest).map_err(|err| err.error)?;
        total += copied;
    }
    Ok(total)
}

fn check_zip_entry_count(entries: usize, code: &'static str) -> AppResult<()> {
    const MAX_ZIP_ENTRIES: usize = 100_000;
    if entries > MAX_ZIP_ENTRIES {
        return Err(AppError::new(code, crate::core::i18n::pick(
            "压缩包包含的文件或文件夹过多。", "The archive contains too many files or folders.",
        )));
    }
    Ok(())
}

/// Write a file atomically: write to a temp file in the same directory, fsync,
/// then rename over the target. On Unix the temp file is created directly with
/// mode `0600` (eliminating any creation-to-chmod permission window).
pub fn atomic_write(path: &Path, bytes: &[u8]) -> AppResult<()> {
    atomic_write_inner(path, bytes, true)
}

/// Write a regenerable cache file atomically (temp file + rename) without
/// forcing an `fsync` barrier. On a sudden power loss the cache simply
/// recomputes on next read, avoiding 4–6 ms disk stalls on cold scans/launches.
pub fn atomic_write_cache(path: &Path, bytes: &[u8]) -> AppResult<()> {
    atomic_write_inner(path, bytes, false)
}

fn atomic_write_inner(path: &Path, bytes: &[u8], durable: bool) -> AppResult<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let file_name = path.file_name().and_then(|s| s.to_str()).unwrap_or("data");
    let tmp = path.with_file_name(format!(".{file_name}.tmp-{}", Uuid::new_v4()));
    {
        let mut opts = fs::OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut file = opts.open(&tmp)?;
        if let Err(err) = file.write_all(bytes).and_then(|()| if durable { file.sync_all() } else { Ok(()) }) {
            drop(file);
            let _ = fs::remove_file(&tmp);
            return Err(err.into());
        }
    }
    if let Err(err) = replace_file(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(err);
    }
    Ok(())
}

pub fn read_json_or_default<T>(path: &Path) -> AppResult<T>
where
    T: DeserializeOwned + Default,
{
    if !path.exists() {
        return Ok(T::default());
    }
    match fs::read(path) {
        Ok(bytes) => match serde_json::from_slice(&bytes) {
            Ok(value) => Ok(value),
            Err(err) => {
                // Keep a backup of a corrupted file instead of silently losing it.
                let backup = path.with_extension(format!("corrupt-{}", now_millis()));
                let _ = fs::rename(path, &backup);
                tracing::warn!(
                    path = %path.display(),
                    backup = %backup.display(),
                    error = %err,
                    "failed to parse json, using defaults"
                );
                Ok(T::default())
            }
        },
        Err(err) => Err(AppError::detail(
            "settings_read",
            crate::core::i18n::pick("读取配置文件失败。", "Couldn't read the settings file."),
            err.to_string(),
        )),
    }
}

pub fn sha1_hex(bytes: &[u8]) -> String {
    use sha1::{Digest, Sha1};
    let mut hasher = Sha1::new();
    hasher.update(bytes);
    hex::encode(hasher.finalize())
}

/// Replace without a delete-before-rename gap, including on Windows.
pub fn replace_file(source: &Path, dest: &Path) -> AppResult<()> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Storage::FileSystem::{
            MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW,
        };
        let source: Vec<u16> = source.as_os_str().encode_wide().chain(Some(0)).collect();
        let dest: Vec<u16> = dest.as_os_str().encode_wide().chain(Some(0)).collect();
        if unsafe {
            MoveFileExW(
                source.as_ptr(),
                dest.as_ptr(),
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            )
        } == 0
        {
            return Err(std::io::Error::last_os_error().into());
        }
    }
    #[cfg(not(windows))]
    fs::rename(source, dest)?;
    Ok(())
}

/// A name made fit for a file name on every system: characters Windows
/// refuses become `_`, trailing dots and spaces go, and Windows reserved device
/// names (`CON`, `NUL`, `COM1`..`LPT9`) are prefixed so backups never fail.
pub fn file_stem_safe(name: &str) -> String {
    let cleaned: String = name.chars().map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { '_' } else { c }).collect();
    let trimmed = cleaned.trim().trim_end_matches(['.', ' ']);
    if trimmed.is_empty() {
        "world".to_string()
    } else if is_windows_reserved_name(trimmed) {
        format!("_{trimmed}")
    } else {
        trimmed.to_string()
    }
}

/// Whether `url` is a clean `https://` URL with a non-empty host, no control
/// characters, and no embedded credentials.
pub fn is_safe_https_url(url: &str) -> bool {
    !url.chars().any(char::is_control)
        && url::Url::parse(url).is_ok_and(|parsed| {
            parsed.scheme() == "https"
                && parsed.username().is_empty()
                && parsed.password().is_none()
                && parsed.host_str().is_some_and(|h| !h.is_empty())
        })
}

/// Whether `url` is safe to pass to the OS web browser: HTTPS with a host, or
/// plain HTTP strictly on localhost / 127.0.0.1, never carrying userinfo credentials.
pub fn is_safe_web_url(url: &str) -> bool {
    !url.chars().any(char::is_control)
        && url::Url::parse(url).is_ok_and(|parsed| {
            parsed.username().is_empty()
                && parsed.password().is_none()
                && match parsed.scheme() {
                    "https" => parsed.host_str().is_some_and(|h| !h.is_empty()),
                    "http" => matches!(parsed.host_str(), Some("localhost" | "127.0.0.1")),
                    _ => false,
                }
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zip_entry_count_checks_policy_boundary() {
        assert!(check_zip_entry_count(100_000, "zip").is_ok());
        assert!(check_zip_entry_count(100_001, "zip").is_err());
    }

    #[test]
    fn replaces_existing_file_in_a_unicode_directory() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("中文 空格/settings.json");
        atomic_write(&path, b"old").unwrap();
        atomic_write(&path, b"new").unwrap();
        assert_eq!(fs::read(path).unwrap(), b"new");
    }

    fn extract_fixture(root: &Path, mapped: &Path) -> AppResult<u64> {
        let data = std::io::Cursor::new(Vec::new());
        let mut writer = zip::ZipWriter::new(data);
        writer.start_file("entry.txt", zip::write::SimpleFileOptions::default()).unwrap();
        writer.write_all(b"new").unwrap();
        let mut archive = zip::ZipArchive::new(writer.finish().unwrap()).unwrap();
        extract_zip_filtered(&mut archive, root, 32, "zip", "过大", "Too large", |_| Ok(Some(mapped.to_owned())))
    }

    #[test]
    fn extractor_checks_the_selected_destination() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("out");
        let outside = dir.path().join("outside");
        for path in [outside.as_path(), Path::new("../outside"), Path::new(r"..\outside"), Path::new("C:/outside")] {
            assert!(extract_fixture(&root, path).is_err());
        }
        assert!(!outside.exists());
        std::fs::write(&outside, b"original").unwrap();
        std::fs::hard_link(&outside, root.join("inside")).unwrap();
        assert_eq!(extract_fixture(&root, Path::new("inside")).unwrap(), 3);
        assert_eq!(fs::read(&outside).unwrap(), b"original");
    }

    #[cfg(unix)]
    #[test]
    fn extractor_refuses_linked_directories_and_files() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("out");
        fs::create_dir(&root).unwrap();
        std::os::unix::fs::symlink(dir.path(), root.join("link")).unwrap();
        assert!(extract_fixture(&root, Path::new("link/file")).is_err());
        assert!(!dir.path().join("file").exists());
        assert!(extract_fixture(&root, Path::new("link")).is_err());
    }

    #[test]
    fn safe_web_url_rejects_prefix_spoofs_and_local_files() {
        assert!(is_safe_web_url("https://modrinth.com/mod/sodium"));
        assert!(is_safe_web_url("http://localhost:5173/"));
        assert!(is_safe_web_url("http://127.0.0.1:8080/callback"));
        assert!(!is_safe_web_url("http://localhost.evil.com/phish"));
        assert!(!is_safe_web_url("http://example.com/"));
        assert!(!is_safe_web_url("file:///etc/hosts"));
        assert!(!is_safe_web_url("javascript:alert(1)"));
    }
}
