//! Replacing the launcher with a downloaded update.
//!
//! - **macOS**: stages the new `.app` before quitting and keeps a backup beside
//!   the previous bundle for rollback; falls back to opening the verified DMG
//!   with clear guidance when running from a DMG, App Translocation, or an
//!   unwritable folder.
//! - **Windows**: waits for exit, then runs NSIS updates in passive mode
//!   (`/P /UPDATE /R`, plus `/NS` when no desktop shortcut exists), or swaps
//!   portable executables in place with retry and rollback backup.
//! - **Linux**: swaps the running AppImage in place and relaunches after exit.
//!
//! Later runs clear backups and temporary work folders left behind by updates.

use std::path::{Path, PathBuf};

/// Outcome of preparing an in-app update package.
pub enum PrepareOutcome {
    /// Helper command is ready to spawn; caller should spawn it and quit.
    Ready(std::process::Command),
    /// In-place replacement is not possible here; caller should open/reveal
    /// the verified package and show `message` instead of failing.
    Manual {
        message: String,
        /// Open the package directly (e.g. a macOS DMG) instead of only
        /// revealing it in the file manager.
        open_file: bool,
    },
}

/// User-facing failure reason paired with optional technical detail.
#[derive(Debug, Clone)]
pub struct PrepareError {
    pub message: String,
    pub detail: Option<String>,
}

impl PrepareError {
    fn user(message: impl Into<String>) -> Self {
        Self { message: message.into(), detail: None }
    }

    fn with_detail(message: impl Into<String>, detail: impl Into<String>) -> Self {
        let detail = detail.into();
        let trimmed = detail.trim();
        Self {
            message: message.into(),
            detail: (!trimmed.is_empty()).then(|| trimmed.to_string()),
        }
    }

    fn err(zh: &'static str, en: &'static str, detail: impl std::fmt::Display) -> Self {
        Self::with_detail(islet::core::i18n::pick(zh, en), detail.to_string())
    }
}

#[cfg(any(target_os = "macos", test))]
pub(crate) fn is_translocated_path(path: &Path) -> bool {
    path.components().any(|c| c.as_os_str() == "AppTranslocation")
}

#[cfg(any(target_os = "macos", test))]
pub(crate) fn is_mounted_volume_path(path: &Path) -> bool {
    let mut comps = path.components();
    matches!(comps.next(), Some(std::path::Component::RootDir))
        && matches!(comps.next(), Some(std::path::Component::Normal(s)) if s == "Volumes")
}

#[cfg(any(target_os = "macos", target_os = "windows", test))]
fn is_dir_writable(dir: &Path) -> bool {
    let probe = dir.join(format!(".islet-update-probe-{}", std::process::id()));
    match std::fs::write(&probe, b"") {
        Ok(()) => {
            let _ = std::fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

#[cfg(target_os = "macos")]
fn running_app_bundle(exe: &Path) -> Option<PathBuf> {
    exe.ancestors()
        .nth(3)
        .filter(|p| p.extension().is_some_and(|x| x == "app"))
        .map(Path::to_path_buf)
}

/// Warning shown in Settings → About when the macOS bundle cannot self-update
/// in place because it was launched from a disk image or App Translocation.
pub fn install_warning() -> Option<String> {
    #[cfg(target_os = "macos")]
    {
        let exe = std::env::current_exe().ok()?;
        let app = running_app_bundle(&exe)?;
        if is_translocated_path(&exe)
            || (is_mounted_volume_path(&app) && !app.parent().is_some_and(is_dir_writable))
        {
            return Some(
                islet::core::i18n::pick(
                    "当前正从安装镜像（DMG）或系统临时隔离目录运行，无法原地自动更新。请将 Islet 拖入「应用程序」文件夹后再运行。",
                    "Islet is running from a disk image (DMG) or App Translocation and can't update in place. Drag Islet into Applications and relaunch it from there.",
                )
                .to_string(),
            );
        }
    }
    None
}

// ---------------------------------------------------------------------------
// macOS
// ---------------------------------------------------------------------------

#[cfg(target_os = "macos")]
const REPLACE_SCRIPT: &[u8] = br#"#!/bin/sh
pid="$1"; staged="$2"; target="$3"; backup="$4"
waited=0
while kill -0 "$pid" 2>/dev/null; do
    waited=$((waited + 1))
    if [ "$waited" -ge 300 ]; then exit 1; fi
    sleep 0.2
done
if [ -e "$backup" ]; then exit 1; fi
mv "$target" "$backup" || exit 1
if /usr/bin/ditto "$staged" "$target"; then
    /usr/bin/open "$target"
else
    rm -rf "$target"
    mv "$backup" "$target"
    /usr/bin/open "$target"
fi
"#;

#[cfg(target_os = "macos")]
pub async fn prepare(file: &Path, cache: &Path) -> Result<PrepareOutcome, PrepareError> {
    use islet::core::i18n::pick;

    let exe = std::env::current_exe()
        .map_err(|e| PrepareError::err("无法确定当前启动器位置。", "Couldn't locate the running launcher.", e))?;
    let Some(target) = running_app_bundle(&exe) else {
        return Ok(PrepareOutcome::Manual {
            open_file: true,
            message: pick(
                "当前不是从已安装的 Islet.app 运行，无法自动替换。已为你打开新版安装包，请将 Islet 拖入「应用程序」文件夹。",
                "Islet isn't running from an installed .app bundle and can't replace itself. The new installer has been opened—drag Islet into Applications.",
            )
            .into(),
        });
    };
    let Some(parent) = target.parent() else {
        return Err(PrepareError::user(pick("应用位置无效。", "Invalid app location.")));
    };

    // Detect read-only DMG / App Translocation / unwritable folder before
    // touching the cache so the player immediately gets the DMG window.
    if is_translocated_path(&exe) || (!is_dir_writable(parent) && is_mounted_volume_path(&target)) {
        return Ok(PrepareOutcome::Manual {
            open_file: true,
            message: pick(
                "当前是从安装镜像（DMG）或系统临时隔离目录运行的，无法原地自动更新。已为你打开新版安装包，请将 Islet 拖入「应用程序」文件夹后重新打开。",
                "Islet is running from a disk image (DMG) or App Translocation and can't replace itself. The new installer has been opened—drag Islet into Applications and relaunch it.",
            )
            .into(),
        });
    }
    if !is_dir_writable(parent) {
        return Ok(PrepareOutcome::Manual {
            open_file: true,
            message: pick(
                "应用所在文件夹没有写入权限，无法原地自动更新。已为你打开新版安装包，请手动将 Islet 拖入「应用程序」文件夹完成更新。",
                "The current app folder isn't writable, so Islet can't replace itself. The new installer has been opened—drag Islet into Applications to finish updating.",
            )
            .into(),
        });
    }

    let work = cache.join(format!("update-{}", std::process::id()));
    std::fs::create_dir_all(&work)
        .map_err(|e| PrepareError::err("无法创建更新临时目录。", "Couldn't create the temporary update folder.", e))?;

    let result = prepare_macos_staged(file, &work, &target, parent).await;
    if result.is_err() {
        let _ = std::fs::remove_dir_all(&work);
    }
    result
}

#[cfg(target_os = "macos")]
async fn prepare_macos_staged(
    file: &Path,
    work: &Path,
    target: &Path,
    parent: &Path,
) -> Result<PrepareOutcome, PrepareError> {
    use islet::core::i18n::pick;
    use std::process::Stdio;

    let mount = work.join("mounted");
    std::fs::create_dir_all(&mount)
        .map_err(|e| PrepareError::err("无法准备镜像挂载目录。", "Couldn't create the disk image mount point.", e))?;
    let attach = tokio::process::Command::new("/usr/bin/hdiutil")
        .args(["attach", "-readonly", "-nobrowse", "-noautoopen", "-mountpoint"])
        .arg(&mount)
        .arg(file)
        .output()
        .await
        .map_err(|e| PrepareError::err("无法调用系统挂载工具打开更新镜像。", "Couldn't run hdiutil to mount the update image.", e))?;
    if !attach.status.success() {
        return Err(PrepareError::with_detail(
            pick("无法挂载更新镜像（DMG），安装包可能损坏或被系统拦截。", "Couldn't mount the update DMG; the file may be damaged or blocked by macOS."),
            String::from_utf8_lossy(&attach.stderr),
        ));
    }

    let staged = work.join("Islet.app");
    let stage_result: Result<(), PrepareError> = async {
        let bundles: Vec<PathBuf> = std::fs::read_dir(&mount)
            .map_err(|e| PrepareError::err("无法读取更新镜像内容。", "Couldn't read the update disk image.", e))?
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "app"))
            .collect();
        if bundles.len() != 1 {
            return Err(PrepareError::user(pick("更新镜像必须包含唯一的应用。", "The update image must contain exactly one app.")));
        }
        let id = tokio::process::Command::new("/usr/libexec/PlistBuddy")
            .args(["-c", "Print :CFBundleIdentifier"])
            .arg(bundles[0].join("Contents/Info.plist"))
            .output()
            .await
            .map_err(|e| PrepareError::err("无法校验更新包的应用标识。", "Couldn't verify the update bundle identifier.", e))?;
        if !id.status.success() || String::from_utf8_lossy(&id.stdout).trim() != "com.saudade.mclauncher" {
            return Err(PrepareError::user(pick("更新包的应用标识不匹配。", "The update's bundle identifier doesn't match.")));
        }
        let copied = tokio::process::Command::new("/usr/bin/ditto")
            .arg(&bundles[0])
            .arg(&staged)
            .output()
            .await
            .map_err(|e| PrepareError::err("无法暂存更新应用。", "Couldn't stage the updated app.", e))?;
        if !copied.status.success() {
            return Err(PrepareError::with_detail(
                pick("无法暂存更新应用。", "Couldn't stage the updated app."),
                String::from_utf8_lossy(&copied.stderr),
            ));
        }
        Ok(())
    }
    .await;

    let _ = tokio::process::Command::new("/usr/bin/hdiutil").arg("detach").arg(&mount).status().await;
    stage_result?;

    let script = work.join("replace.sh");
    std::fs::write(&script, REPLACE_SCRIPT)
        .map_err(|e| PrepareError::err("无法写入更新脚本。", "Couldn't write the update helper script.", e))?;
    let backup = parent.join(format!("Islet.previous-{}.app.backup", std::process::id()));
    if backup.exists() {
        return Err(PrepareError::user(pick("旧版本备份已存在，请稍后重试。", "A backup of the old version already exists; try again later.")));
    }
    let mut helper = std::process::Command::new("/bin/sh");
    helper
        .arg(script)
        .arg(std::process::id().to_string())
        .arg(staged)
        .arg(target)
        .arg(backup)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    Ok(PrepareOutcome::Ready(helper))
}

// ---------------------------------------------------------------------------
// Windows
// ---------------------------------------------------------------------------

#[cfg(any(windows, test))]
pub(crate) fn windows_is_portable_package(file: &Path) -> bool {
    file.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|name| name.to_ascii_lowercase().ends_with("-portable.exe"))
}

/// Destination path when updating a Windows portable executable in place:
/// advances default versioned names (`Islet-0.5.9-x64-portable.exe`) to the
/// new release name, while preserving custom names (`Islet.exe`).
#[cfg(any(windows, test))]
pub(crate) fn windows_portable_target(current_exe: &Path, downloaded_file: &Path) -> PathBuf {
    let lower = current_exe
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if lower.starts_with("islet-")
        && lower.ends_with("-portable.exe")
        && let (Some(dir), Some(new_name)) = (current_exe.parent(), downloaded_file.file_name())
    {
        return dir.join(new_name);
    }
    current_exe.to_path_buf()
}

/// NSIS flags for smooth in-app updates: `/P` (passive progress), `/UPDATE`
/// (keep data and install dir), `/R` (relaunch), plus `/NS` when no desktop
/// shortcut currently exists.
#[cfg(any(windows, test))]
pub(crate) fn windows_nsis_update_args(has_desktop_shortcut: bool) -> &'static [&'static str] {
    if has_desktop_shortcut {
        &["/P", "/UPDATE", "/R"]
    } else {
        &["/P", "/UPDATE", "/R", "/NS"]
    }
}

#[cfg(windows)]
fn has_windows_desktop_shortcut() -> bool {
    ["USERPROFILE", "OneDrive", "OneDriveConsumer", "PUBLIC"]
        .into_iter()
        .filter_map(std::env::var_os)
        .any(|base| PathBuf::from(base).join("Desktop").join("Islet.lnk").is_file())
}

#[cfg(windows)]
fn hidden_powershell(script: &str) -> std::process::Command {
    use std::os::windows::process::CommandExt;
    use std::process::Stdio;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let ps = std::env::var_os("SystemRoot")
        .map(|root| PathBuf::from(root).join("System32\\WindowsPowerShell\\v1.0\\powershell.exe"))
        .filter(|p| p.is_file())
        .unwrap_or_else(|| PathBuf::from("powershell.exe"));

    let mut cmd = std::process::Command::new(ps);
    cmd.creation_flags(CREATE_NO_WINDOW)
        .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", script])
        .env("ISLET_PID", std::process::id().to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    cmd
}

#[cfg(windows)]
fn prepare_windows_portable(file: &Path, current_exe: &Path) -> Result<PrepareOutcome, PrepareError> {
    use islet::core::i18n::pick;

    let Some(dir) = current_exe.parent() else {
        return Err(PrepareError::user(pick("应用位置无效。", "Invalid app location.")));
    };
    if !is_dir_writable(dir) {
        return Ok(PrepareOutcome::Manual {
            open_file: false,
            message: pick(
                "当前便携版所在文件夹没有写入权限，无法原地替换。已在文件夹中显示新版便携程序，请手动替换。",
                "The portable launcher's folder isn't writable, so it can't replace itself. The new portable executable is shown in its folder—replace it manually.",
            )
            .into(),
        });
    }

    let pid = std::process::id();
    let target = windows_portable_target(current_exe, file);
    let staged = dir.join(format!(".islet-update-{pid}.tmp"));
    let old_name = current_exe
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "islet.exe".to_string());
    let backup = dir.join(format!("{old_name}.previous-{pid}.backup"));
    if backup.exists() {
        return Err(PrepareError::user(pick("旧版本备份已存在，请稍后重试。", "A backup of the old version already exists; try again later.")));
    }
    if let Err(err) = std::fs::copy(file, &staged) {
        let _ = std::fs::remove_file(&staged);
        return Err(PrepareError::err("无法在当前目录准备新版便携程序。", "Couldn't stage the updated portable executable.", err));
    }

    // Paths travel through environment variables + -LiteralPath so spaces,
    // brackets, non-ASCII characters, and shell metacharacters are always safe.
    let script = r#"Wait-Process -Id ([int]$env:ISLET_PID) -Timeout 15 -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 300
if (Test-Path -LiteralPath $env:ISLET_BACKUP) { exit 1 }
$movedOld = $false
for ($i = 0; $i -lt 5; $i++) {
    try {
        Move-Item -LiteralPath $env:ISLET_OLD -Destination $env:ISLET_BACKUP -Force -ErrorAction Stop
        $movedOld = $true
        break
    } catch { Start-Sleep -Milliseconds 300 }
}
if (-not $movedOld) {
    Remove-Item -LiteralPath $env:ISLET_STAGED -Force -ErrorAction SilentlyContinue
    if (Test-Path -LiteralPath $env:ISLET_OLD) { Start-Process -FilePath $env:ISLET_OLD }
    exit 1
}
try {
    Move-Item -LiteralPath $env:ISLET_STAGED -Destination $env:ISLET_TARGET -Force -ErrorAction Stop
    Start-Process -FilePath $env:ISLET_TARGET
} catch {
    if ((Test-Path -LiteralPath $env:ISLET_BACKUP) -and -not (Test-Path -LiteralPath $env:ISLET_OLD)) {
        Move-Item -LiteralPath $env:ISLET_BACKUP -Destination $env:ISLET_OLD -Force -ErrorAction SilentlyContinue
    }
    if (Test-Path -LiteralPath $env:ISLET_OLD) { Start-Process -FilePath $env:ISLET_OLD }
}"#;

    let mut cmd = hidden_powershell(script);
    cmd.env("ISLET_OLD", current_exe)
        .env("ISLET_STAGED", &staged)
        .env("ISLET_TARGET", &target)
        .env("ISLET_BACKUP", &backup);
    Ok(PrepareOutcome::Ready(cmd))
}

#[cfg(windows)]
pub fn prepare_windows(file: &Path) -> Result<PrepareOutcome, PrepareError> {
    use islet::core::i18n::pick;

    let is_msi = file.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("msi"));
    let is_exe = file.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("exe"));
    if !is_msi && !is_exe {
        return Err(PrepareError::user(pick("更新包不是 Windows 安装程序。", "This package isn't a Windows installer.")));
    }

    let current_exe = std::env::current_exe().ok();
    if is_exe
        && windows_is_portable_package(file)
        && let Some(exe) = current_exe.as_deref()
    {
        return prepare_windows_portable(file, exe);
    }

    let is_portable_install = current_exe
        .as_deref()
        .is_some_and(islet::core::update::is_windows_portable_exe);
    let passive_args: &[&str] = if is_exe && !is_portable_install && !windows_is_portable_package(file) {
        windows_nsis_update_args(has_windows_desktop_shortcut())
    } else {
        &[]
    };

    let launch = if is_msi {
        "Start-Process -FilePath 'msiexec.exe' -ArgumentList @('/i', $env:ISLET_INSTALLER)"
    } else if !passive_args.is_empty() {
        "Start-Process -FilePath $env:ISLET_INSTALLER -ArgumentList ($env:ISLET_ARGS -split ' ')"
    } else {
        "Start-Process -FilePath $env:ISLET_INSTALLER"
    };
    let script = format!(
        "Wait-Process -Id ([int]$env:ISLET_PID) -Timeout 15 -ErrorAction SilentlyContinue\nStart-Sleep -Milliseconds 300\n{launch}"
    );
    let mut cmd = hidden_powershell(&script);
    cmd.env("ISLET_INSTALLER", file);
    if !passive_args.is_empty() {
        cmd.env("ISLET_ARGS", passive_args.join(" "));
    }
    Ok(PrepareOutcome::Ready(cmd))
}

// ---------------------------------------------------------------------------
// Linux
// ---------------------------------------------------------------------------

#[cfg(target_os = "linux")]
const RESTART_SCRIPT: &str = r#"pid="$1"; target="$2"
waited=0
while kill -0 "$pid" 2>/dev/null; do
    waited=$((waited + 1))
    if [ "$waited" -ge 300 ]; then exit 1; fi
    sleep 0.2
done
exec "$target""#;

#[cfg(target_os = "linux")]
pub fn prepare_appimage(file: &Path) -> Result<PrepareOutcome, PrepareError> {
    use islet::core::i18n::pick;
    use std::os::unix::fs::PermissionsExt;

    let Some(target) = std::env::var_os("APPIMAGE").map(PathBuf::from).filter(|p| p.is_file()) else {
        return Ok(PrepareOutcome::Manual {
            open_file: false,
            message: pick(
                "自动替换需要从 AppImage 运行；已在文件夹中显示新版安装包，请手动更新。",
                "Automatic replacement requires running as an AppImage; the new package is shown in its folder.",
            )
            .into(),
        });
    };
    let (Some(parent), Some(name)) = (target.parent(), target.file_name()) else {
        return Err(PrepareError::user(pick("应用位置无效。", "Invalid app location.")));
    };
    let staged = parent.join(format!(".{}.update-{}", name.to_string_lossy(), std::process::id()));
    let copy = || -> std::io::Result<()> {
        std::fs::copy(file, &staged)?;
        std::fs::set_permissions(&staged, std::fs::Permissions::from_mode(0o755))?;
        std::fs::File::open(&staged)?.sync_all()?;
        std::fs::rename(&staged, &target)
    };
    if let Err(error) = copy() {
        let _ = std::fs::remove_file(&staged);
        if error.kind() == std::io::ErrorKind::PermissionDenied {
            return Ok(PrepareOutcome::Manual {
                open_file: false,
                message: pick(
                    "AppImage 所在文件夹没有写入权限，无法原地替换。已在文件夹中显示新版 AppImage，请手动替换。",
                    "The AppImage's folder isn't writable, so it can't replace itself. The new AppImage is shown in its folder—replace it manually.",
                )
                .into(),
            });
        }
        return Err(PrepareError::err("无法替换 AppImage 文件。", "Couldn't replace the AppImage file.", error));
    }
    let mut helper = std::process::Command::new("/bin/sh");
    helper
        .args(["-c", RESTART_SCRIPT, "islet-restart"])
        .arg(std::process::id().to_string())
        .arg(&target)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    Ok(PrepareOutcome::Ready(helper))
}

// ---------------------------------------------------------------------------
// Post-update cleanup
// ---------------------------------------------------------------------------

/// Clears what earlier updates left behind once this version has run for a minute.
pub fn clean_up_later(cache: PathBuf) {
    let started = std::time::SystemTime::now();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(60));
        let current = format!("update-{}", std::process::id());
        let entries = |dir: &Path| std::fs::read_dir(dir).into_iter().flatten().flatten();
        for entry in entries(&cache) {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with("update-") && name != current {
                let _ = std::fs::remove_dir_all(entry.path());
            }
        }
        // Downloads from this run stay: one may be waiting to be installed.
        for entry in entries(&cache.join("updates")) {
            if entry.metadata().and_then(|m| m.modified()).is_ok_and(|at| at < started) {
                let _ = std::fs::remove_file(entry.path());
            }
        }
        #[cfg(target_os = "macos")]
        for backup in old_backups() {
            match std::fs::remove_dir_all(&backup) {
                Ok(()) => tracing::info!(path = %backup.display(), "removed the app left from the last update"),
                Err(error) => tracing::warn!(path = %backup.display(), %error, "couldn't remove an old app backup"),
            }
        }
        #[cfg(windows)]
        for leftover in old_windows_leftovers() {
            match std::fs::remove_file(&leftover) {
                Ok(()) => tracing::info!(path = %leftover.display(), "removed portable update leftover"),
                Err(error) => tracing::warn!(path = %leftover.display(), %error, "couldn't remove portable update leftover"),
            }
        }
    });
}

#[cfg(target_os = "macos")]
fn old_backups() -> Vec<PathBuf> {
    let Some(app) = std::env::current_exe().ok().and_then(|exe| running_app_bundle(&exe)) else {
        return Vec::new();
    };
    let Some(parent) = app.parent() else { return Vec::new() };
    std::fs::read_dir(parent)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            name.starts_with("Islet.previous-")
                && name.ends_with(".app.backup")
                && p.join("Contents/Info.plist").is_file()
        })
        .collect()
}

#[cfg(windows)]
fn old_windows_leftovers() -> Vec<PathBuf> {
    let Some(parent) = std::env::current_exe().ok().and_then(|exe| exe.parent().map(Path::to_path_buf)) else {
        return Vec::new();
    };
    let current_tmp = format!(".islet-update-{}.tmp", std::process::id());
    std::fs::read_dir(parent)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            if !p.is_file() {
                return false;
            }
            let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            (name.contains(".previous-") && name.ends_with(".backup"))
                || (name.starts_with(".islet-update-") && name.ends_with(".tmp") && name != current_tmp)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_translocation_and_mounted_volume_paths() {
        assert!(is_translocated_path(Path::new(
            "/private/var/folders/49/abc/T/AppTranslocation/0D10DDA6-6C05/d/Islet.app/Contents/MacOS/islet"
        )));
        assert!(!is_translocated_path(Path::new("/Applications/Islet.app/Contents/MacOS/islet")));
        assert!(is_mounted_volume_path(Path::new("/Volumes/Islet 2/Islet.app")));
        assert!(!is_mounted_volume_path(Path::new("/Applications/Islet.app")));
        assert!(!is_mounted_volume_path(Path::new("/Users/player/Volumes/Islet.app")));

        let tmp = std::env::temp_dir().join(format!("islet-writable-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        assert!(is_dir_writable(&tmp));
        assert!(!is_dir_writable(&tmp.join("does-not-exist")));
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn windows_portable_naming_and_nsis_args_behave_as_expected() {
        assert!(windows_is_portable_package(Path::new("Islet-0.5.10-x64-portable.exe")));
        assert!(windows_is_portable_package(Path::new("ISLET-0.5.10-ARM64-PORTABLE.EXE")));
        assert!(!windows_is_portable_package(Path::new("Islet-0.5.10-x64-setup.exe")));

        assert_eq!(
            windows_portable_target(
                Path::new("/portable/Islet-0.5.9-x64-portable.exe"),
                Path::new("/cache/Islet-0.5.10-x64-portable.exe"),
            ),
            PathBuf::from("/portable/Islet-0.5.10-x64-portable.exe")
        );
        assert_eq!(
            windows_portable_target(
                Path::new("/portable/Islet.exe"),
                Path::new("/cache/Islet-0.5.10-x64-portable.exe"),
            ),
            PathBuf::from("/portable/Islet.exe")
        );

        assert_eq!(windows_nsis_update_args(true), &["/P", "/UPDATE", "/R"]);
        assert_eq!(windows_nsis_update_args(false), &["/P", "/UPDATE", "/R", "/NS"]);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn replacement_preserves_backup_and_rolls_back_a_failed_copy() {
        let root = std::env::temp_dir().join(format!("mc-update-test-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        for fail_copy in [false, true] {
            let case = root.join(if fail_copy { "rollback" } else { "success" });
            let target = case.join("old app 'quoted'.app");
            let staged = case.join("new app.app");
            let backup = case.join("previous.app");
            std::fs::create_dir_all(&target).unwrap();
            std::fs::create_dir_all(&staged).unwrap();
            std::fs::write(target.join("version"), "old").unwrap();
            std::fs::write(staged.join("version"), "new").unwrap();
            let mut script = String::from_utf8(REPLACE_SCRIPT.to_vec())
                .unwrap()
                .replace("/usr/bin/open \"$target\"", "true");
            if fail_copy {
                script = script.replace("/usr/bin/ditto", "/usr/bin/false");
            }
            let file = case.join("apply.sh");
            std::fs::write(&file, script).unwrap();
            let status = std::process::Command::new("/bin/sh")
                .arg(file)
                .arg("99999999")
                .arg(&staged)
                .arg(&target)
                .arg(&backup)
                .status()
                .unwrap();
            assert!(status.success());
            assert_eq!(
                std::fs::read_to_string(target.join("version")).unwrap(),
                if fail_copy { "old" } else { "new" }
            );
            if !fail_copy {
                assert_eq!(std::fs::read_to_string(backup.join("version")).unwrap(), "old");
            }
        }
        std::fs::remove_dir_all(root).unwrap();
    }
}
