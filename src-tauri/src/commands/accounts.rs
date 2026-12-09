//! Account, Microsoft sign-in, skin, and cape commands.
use std::path::PathBuf;

use tauri::State;

use islet::services::{LocalSnapshot, LoginMode};

use crate::LauncherState;

use super::{CmdResult, blocking, fail};

/// Microsoft login needs a Client ID from settings or baked into the build.
#[tauri::command]
pub async fn login_configured(state: State<'_, LauncherState>) -> CmdResult<bool> {
    let settings = state.services().settings.get();
    Ok(!settings.effective_client_id().trim().is_empty())
}

#[tauri::command]
pub async fn account_capes(state: State<'_, LauncherState>, id: String) -> CmdResult<Vec<islet::core::auth::microsoft::Cape>> {
    state.services().account_capes(&id).await.map_err(fail)
}

#[tauri::command]
pub async fn change_skin(app: tauri::AppHandle, state: State<'_, LauncherState>, id: String, path: Option<String>, slim: bool) -> CmdResult<Option<LocalSnapshot>> {
    let services = state.services();
    let png = if let Some(path) = path {
        let (path, bytes) = blocking(move || {
            use std::io::Read;
            let path = super::files::take(super::files::Purpose::Skin, &PathBuf::from(path))?;
            let mut bytes = Vec::new();
            std::fs::File::open(&path)?.take(1024 * 1024 + 1).read_to_end(&mut bytes)?;
            islet::core::auth::check_skin(&bytes)?;
            Ok((path, bytes))
        }).await?;
        let account = services.accounts.get(&id).ok_or_else(|| fail(islet::core::error::AppError::new(
            "account", islet::core::i18n::pick("账号不存在。", "The account doesn't exist."))))?;
        let name = &account.username;
        let file = path.display();
        let message = islet::tr!("将 {file:?} 上传为 {name:?} 的 Minecraft 皮肤？", "Upload {file:?} as the Minecraft skin for {name:?}?");
        if !super::confirm(&app, islet::core::i18n::pick("上传皮肤", "Upload skin"), message).await {
            return Ok(None);
        }
        // Upload the bytes read before the confirmation, not a second open.
        Some(bytes)
    } else {
        None
    };
    services.change_skin(&id, png, slim).await.map_err(fail)?;
    Ok(Some(services.snapshot()))
}

#[tauri::command]
pub async fn set_cape(state: State<'_, LauncherState>, id: String, cape: Option<String>) -> CmdResult<()> {
    state.services().set_cape(&id, cape.as_deref()).await.map_err(fail)
}

#[tauri::command]
pub async fn remove_account(state: State<'_, LauncherState>, id: String) -> CmdResult<LocalSnapshot> {
    let services = state.services();
    services.remove_account(&id).map_err(fail)?;
    Ok(services.snapshot())
}

#[tauri::command]
pub async fn set_active_account(
    state: State<'_, LauncherState>,
    id: Option<String>,
) -> CmdResult<LocalSnapshot> {
    let services = state.services();
    services.set_active_account(id).map_err(fail)?;
    Ok(services.snapshot())
}

#[tauri::command]
pub async fn start_login(state: State<'_, LauncherState>, mode: LoginMode) -> CmdResult<String> {
    state.services().start_login(mode).map_err(fail)
}

#[tauri::command]
pub async fn cancel_login(state: State<'_, LauncherState>, login_id: String) -> CmdResult<()> {
    state.services().cancel_login(&login_id);
    Ok(())
}
