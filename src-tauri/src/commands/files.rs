//! Only native selection and OS file events can authorize a path for IPC.
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use islet::core::{error::AppError, i18n::pick};
use serde::Deserialize;
use tauri::AppHandle;
use tauri_plugin_dialog::DialogExt;

use super::{CmdResult, blocking, dialog_path};

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Purpose {
    Mods,
    Restore,
    Pack,
    UpdatePack,
    ResourcePacks,
    Shaders,
    Datapacks,
    SaveZip,
    SaveFolder,
    GameDir,
    ImportGame,
    ServerDir,
    Skin,
    Storage,
    ExportSave,
    ExportPack,
}

struct Grant {
    purpose: Purpose,
    requested: PathBuf,
    resolved: PathBuf,
    at: Instant,
}
static GRANTS: Mutex<Vec<Grant>> = Mutex::new(Vec::new());
const MAX_GRANTS: usize = 1024;
const LIFETIME: Duration = Duration::from_secs(300);

fn denied() -> AppError {
    AppError::new(
        "file_selection",
        pick(
            "请重新通过系统对话框选择文件，或重新拖入文件。",
            "Select the file again in the system dialog, or drop it again.",
        ),
    )
}

impl Purpose {
    fn directory(self) -> bool {
        matches!(
            self,
            Self::SaveFolder | Self::GameDir | Self::ImportGame | Self::ServerDir | Self::Storage
        )
    }

    fn extensions(self) -> &'static [&'static str] {
        match self {
            Self::Mods => &["jar", "litemod"],
            Self::Pack | Self::UpdatePack | Self::ExportPack => &["mrpack", "zip"],
            Self::Restore
            | Self::ResourcePacks
            | Self::Shaders
            | Self::Datapacks
            | Self::SaveZip
            | Self::ExportSave => &["zip"],
            Self::Skin => &["png"],
            _ => &[],
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::Mods => pick("选择要安装的模组", "Select mods to install"),
            Self::Restore => pick("选择要恢复的备份", "Select backup to restore"),
            Self::Pack => pick("选择要导入的整合包", "Select modpack to import"),
            Self::UpdatePack => pick(
                "选择用于更新的整合包",
                "Select modpack to apply as an update",
            ),
            Self::ResourcePacks => pick("选择资源包", "Select resource packs"),
            Self::Shaders => pick("选择光影包", "Select shader packs"),
            Self::Datapacks => pick("选择数据包", "Select datapacks"),
            Self::SaveZip | Self::SaveFolder => pick("选择要导入的存档", "Select save to import"),
            Self::GameDir | Self::ImportGame => pick("选择游戏文件夹", "Select game folder"),
            Self::ServerDir => pick("选择服务端的导出目录", "Select server export folder"),
            Self::Skin => pick("选择要上传的皮肤图片", "Select skin image to upload"),
            Self::Storage => pick("选择空的数据目录", "Select an empty data folder"),
            Self::ExportSave => pick("导出存档", "Export save"),
            Self::ExportPack => pick("导出整合包", "Export modpack"),
        }
    }
}

fn resolve(purpose: Purpose, path: &Path) -> Result<PathBuf, AppError> {
    if !path.is_absolute() {
        return Err(denied());
    }
    let check_extension = |path: &Path| {
        purpose.extensions().is_empty()
            || path.extension().is_some_and(|ext| {
                purpose
                    .extensions()
                    .iter()
                    .any(|expected| ext.eq_ignore_ascii_case(expected))
            })
    };
    if !check_extension(path) {
        return Err(denied());
    }
    if matches!(purpose, Purpose::ExportSave | Purpose::ExportPack) {
        let name = path.file_name().ok_or_else(denied)?;
        let parent = path.parent().ok_or_else(denied)?.canonicalize()?;
        let result = parent.join(name);
        if !matches!(std::fs::symlink_metadata(&result), Err(e) if e.kind() == std::io::ErrorKind::NotFound)
        {
            return Err(AppError::new(
                "file_exists",
                pick(
                    "请选择尚不存在的文件名。",
                    "Choose a new filename that does not already exist.",
                ),
            ));
        }
        return Ok(result);
    }
    let resolved = path.canonicalize()?;
    if purpose.directory() {
        if !resolved.is_dir() {
            return Err(denied());
        }
    } else if !resolved.is_file() || !check_extension(&resolved) {
        return Err(denied());
    }
    Ok(resolved)
}

pub(crate) fn grant(purpose: Purpose, path: PathBuf) -> Result<String, AppError> {
    let resolved = resolve(purpose, &path)?;
    let display = path.to_str().ok_or_else(denied)?.to_owned();
    let mut grants = GRANTS.lock().unwrap_or_else(|e| e.into_inner());
    grants.retain(|g| g.at.elapsed() < LIFETIME && !(g.purpose == purpose && g.requested == path));
    if grants.len() >= MAX_GRANTS {
        grants.remove(0);
    }
    grants.push(Grant {
        purpose,
        requested: path,
        resolved,
        at: Instant::now(),
    });
    Ok(display)
}

pub(crate) fn take(purpose: Purpose, path: &Path) -> Result<PathBuf, AppError> {
    take_many(purpose, &[path.to_path_buf()]).map(|mut paths| paths.remove(0))
}

pub(super) fn take_many(purpose: Purpose, paths: &[PathBuf]) -> Result<Vec<PathBuf>, AppError> {
    if paths.is_empty() || paths.len() > MAX_GRANTS {
        return Err(denied());
    }
    let mut grants = GRANTS.lock().unwrap_or_else(|e| e.into_inner());
    grants.retain(|g| g.at.elapsed() < LIFETIME);
    let mut seen = HashSet::new();
    let mut authorized = Vec::with_capacity(paths.len());
    for path in paths {
        if !seen.insert(path) {
            return Err(denied());
        }
        let grant = grants
            .iter()
            .find(|g| g.purpose == purpose && g.requested == *path)
            .ok_or_else(denied)?;
        authorized.push(grant.resolved.clone());
    }
    grants.retain(|g| g.purpose != purpose || !seen.contains(&g.requested));
    drop(grants);
    for (path, resolved) in paths.iter().zip(&authorized) {
        if resolve(purpose, path)? != *resolved {
            return Err(denied());
        }
    }
    Ok(authorized)
}

pub(crate) fn allow_dropped(paths: &[PathBuf]) {
    for path in paths.iter().take(MAX_GRANTS) {
        for purpose in [Purpose::Mods, Purpose::Pack, Purpose::Skin] {
            if purpose.extensions().iter().any(|ext| {
                path.extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case(ext))
            }) {
                let _ = grant(purpose, path.clone());
                break;
            }
        }
    }
}

#[tauri::command]
pub async fn choose_local_files(app: AppHandle, purpose: Purpose) -> CmdResult<Vec<String>> {
    blocking(move || {
        if matches!(
            purpose,
            Purpose::ImportGame | Purpose::ExportSave | Purpose::ExportPack
        ) {
            return Err(denied());
        }
        let dialog = app.dialog().file().set_title(purpose.title());
        let paths = if purpose.directory() {
            dialog_path(dialog.blocking_pick_folder())?
                .into_iter()
                .collect()
        } else {
            let dialog = dialog.add_filter(purpose.title(), purpose.extensions());
            if matches!(
                purpose,
                Purpose::Mods | Purpose::ResourcePacks | Purpose::Shaders | Purpose::Datapacks
            ) {
                dialog
                    .blocking_pick_files()
                    .unwrap_or_default()
                    .into_iter()
                    .map(|p| dialog_path(Some(p)).map(Option::unwrap))
                    .collect::<Result<Vec<_>, _>>()?
            } else {
                dialog_path(dialog.blocking_pick_file())?
                    .into_iter()
                    .collect()
            }
        };
        if paths.len() > MAX_GRANTS {
            return Err(denied());
        }
        paths.into_iter().map(|path| grant(purpose, path)).collect()
    })
    .await
}

#[tauri::command]
pub async fn choose_export_path(
    app: AppHandle,
    purpose: Purpose,
    default_name: String,
) -> CmdResult<Option<String>> {
    blocking(move || {
        if !matches!(purpose, Purpose::ExportSave | Purpose::ExportPack) {
            return Err(denied());
        }
        let name = islet::core::manage::single_name(&default_name)?;
        dialog_path(
            app.dialog()
                .file()
                .set_title(purpose.title())
                .set_file_name(name)
                .add_filter(purpose.title(), purpose.extensions())
                .blocking_save_file(),
        )?
        .map(|path| grant(purpose, path))
        .transpose()
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selection_is_scoped_and_spent_once() {
        let dir = std::env::temp_dir().join(format!("islet-grant-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("fixture.zip");
        let unrelated = dir.join("unrelated.zip");
        std::fs::write(&path, b"test fixture").unwrap();
        std::fs::write(&unrelated, b"test fixture").unwrap();
        grant(Purpose::Pack, path.clone()).unwrap();
        assert!(take(Purpose::UpdatePack, &path).is_err());
        assert!(take(Purpose::Pack, &unrelated).is_err());
        assert_eq!(
            take(Purpose::Pack, &path).unwrap(),
            path.canonicalize().unwrap()
        );
        assert!(take(Purpose::Pack, &path).is_err());
        assert!(grant(Purpose::ExportSave, path).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
