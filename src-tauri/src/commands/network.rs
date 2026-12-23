//! Multiplayer server list, status pings, mod sync checks, and remote SSH server management commands.
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;
use islet::core::i18n::pick;

use islet::core::servers;

use crate::LauncherState;

use super::{CmdResult, blocking, fail};

#[tauri::command]
pub async fn list_servers(state: State<'_, LauncherState>, id: String) -> CmdResult<Vec<servers::ServerEntry>> {
    let services = state.services();
    blocking(move || servers::list(&services.paths, &id)).await
}

/// The game rewrites servers.dat while it runs, so edits wait until it exits.
#[tauri::command]
pub async fn edit_server(
    state: State<'_, LauncherState>,
    id: String,
    change: servers::ServerEdit,
) -> CmdResult<Vec<servers::ServerEntry>> {
    let services = state.services();
    blocking(move || {
        let _busy = services.claim(&id)?;
        servers::edit(&services.paths, &id, change)?;
        servers::list(&services.paths, &id)
    })
    .await
}

#[tauri::command]
pub async fn ping_server(state: State<'_, LauncherState>, address: String) -> CmdResult<servers::ServerStatus> {
    let client = state.services().http_client().map_err(fail)?;
    servers::ping_public(&client, &address).await.map_err(fail)
}

/// Only an explicit operating-system confirmation permits a one-time local check.
#[tauri::command]
pub async fn ping_local_server(app: AppHandle, state: State<'_, LauncherState>, address: String) -> CmdResult<Option<servers::ServerStatus>> {
    servers::parse_address(&address).map_err(fail)?;
    let message = islet::tr!("允许启动器向 {address:?} 查询一次 Minecraft 服务器状态？只在你认识这个地址时继续。",
        "Allow Islet to check the Minecraft server at {address:?} once? Continue only if you recognize this address.");
    if !super::confirm(&app, pick("查询本地服务器", "Check local server"), message).await {
        return Ok(None);
    }
    state.services().ping_server(&address).await.map(Some).map_err(fail)
}

/// The mods a world lacks for a server it was imported to join; none when
/// it has them all.
#[tauri::command]
pub async fn check_server_mods(state: State<'_, LauncherState>, id: String, address: String) -> CmdResult<Option<islet::core::server_mods::Check>> {
    let services = state.services();
    blocking(move || services.check_server_mods(&id, &address)).await
}

#[tauri::command]
pub async fn remote_info(state: State<'_, LauncherState>, id: String) -> CmdResult<islet::services::RemoteInfo> {
    state.services().remote_info(&id).map_err(fail)
}

#[tauri::command]
pub async fn remote_connect(app: AppHandle, state: State<'_, LauncherState>, id: String, target: islet::core::remote::Target, secret: Option<String>) -> CmdResult<islet::core::remote::Probe> {
    let server = format!("{}@{}:{}", target.user, target.host, target.port);
    let method = if target.auth == "key" {
        islet::tr!("私钥 {:?}", "Private key {:?}", target.key_path.as_deref().unwrap_or_default())
    } else { pick("密码", "Password").to_owned() };
    state.services().remote_connect(&id, target, secret, move |fingerprint| async move {
        let message = islet::tr!("请与服务器管理员核对 {server} 的主机指纹，确认后将登录。\n\n{fingerprint}\n\n{method}",
                                 "Verify the host fingerprint for {server} with its administrator before signing in.\n\n{fingerprint}\n\n{method}");
        super::confirm(&app, pick("信任 SSH 服务器", "Trust SSH server"), message).await
    }).await.map_err(fail)
}

#[tauri::command]
pub async fn remote_settings(state: State<'_, LauncherState>, id: String, target: islet::core::remote::Target) -> CmdResult<()> {
    state.services().remote_settings(&id, target).await.map_err(fail)
}

#[tauri::command]
pub async fn remote_forget(app: AppHandle, state: State<'_, LauncherState>, id: String) -> CmdResult<bool> {
    let services = state.services();
    let Some(target) = islet::core::remote::load(&services.paths, &id) else { return Ok(true) };
    let server = format!("{}@{}:{}", target.user, target.host, target.port);
    if !super::confirm(&app, pick("忘记 SSH 服务器", "Forget SSH server"),
        islet::tr!("移除 {server} 的已保存指纹和登录凭据？", "Remove the saved host fingerprint and credentials for {server}?")).await {
        return Ok(false);
    }
    services.remote_forget(&id, &target).map_err(fail)?;
    Ok(true)
}

#[tauri::command]
pub async fn remote_status(state: State<'_, LauncherState>, id: String) -> CmdResult<islet::services::RemoteStatus> {
    state.services().remote_status(&id).await.map_err(fail)
}

#[tauri::command]
pub async fn remote_action(state: State<'_, LauncherState>, id: String, action: String) -> CmdResult<String> {
    state.services().remote_action(&id, &action).await.map_err(fail)
}

#[tauri::command]
pub async fn remote_command(state: State<'_, LauncherState>, id: String, text: String) -> CmdResult<()> {
    state.services().remote_command(&id, &text).await.map_err(fail)
}

#[tauri::command]
pub async fn remote_log(state: State<'_, LauncherState>, id: String, lines: u32) -> CmdResult<String> {
    state.services().remote_log(&id, lines).await.map_err(fail)
}

#[tauri::command]
pub async fn remote_download_backup(app: AppHandle, state: State<'_, LauncherState>, id: String, name: String) -> CmdResult<bool> {
    let backup = islet::core::remote::backup_name(&name).map_err(fail)?;
    let filename = backup.trim_start_matches("backups/").to_owned();
    let destination = blocking(move || super::dialog_path(app.dialog().file()
        .set_title(pick("保存服务器备份", "Save server backup"))
        .set_file_name(filename).add_filter("Tar / gzip", &["gz"]).blocking_save_file())).await?;
    let Some(path) = destination else { return Ok(false) };
    state.services().remote_download_backup(&id, &name, &path).await.map_err(fail)?;
    Ok(true)
}
