//! Commands the web UI calls through `invoke`. Mutations return a fresh
//! snapshot so the UI keeps a single copy of settings, accounts and instances;
//! long work runs on the service runtime and reports back through events.
mod accounts;
mod content;
pub(crate) mod files;
mod instances;
mod network;

pub use accounts::*;
pub use content::*;
pub use instances::*;
pub use network::*;

use std::path::PathBuf;

use serde::Deserialize;
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;

use islet::core::content::{self as core_content, ContentKind};
use islet::core::error::{AppError, ErrorPayload};
use islet::core::i18n::Language;
use islet::core::manage;
use islet::core::platform;
use islet::core::screenshots;
use islet::core::settings::Settings;
use islet::services::{LocalSnapshot, RunningWork};

use crate::LauncherState;

pub(super) type CmdResult<T> = Result<T, ErrorPayload>;

pub(super) fn fail(error: AppError) -> ErrorPayload {
    error.to_payload()
}

/// Run blocking file work off the async runtime so other commands stay live.
pub(super) async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, AppError> + Send + 'static,
) -> CmdResult<T> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|error| fail(AppError::detail("runtime", islet::core::i18n::pick("后台任务失败。", "A background task failed."), error.to_string())))?
        .map_err(fail)
}

fn dialog_path(file: Option<tauri_plugin_dialog::FilePath>) -> Result<Option<PathBuf>, AppError> {
    file.map(|file| file.into_path().map_err(|err| AppError::detail(
        "dialog", islet::core::i18n::pick("请选择本机文件。", "Choose a local file."), err.to_string(),
    ))).transpose()
}

async fn confirm(app: &AppHandle, title: &'static str, message: String) -> bool {
    use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
    let (send, recv) = tokio::sync::oneshot::channel();
    app.dialog().message(message).title(title).kind(MessageDialogKind::Warning)
        .buttons(MessageDialogButtons::OkCancel).show(move |ok| { let _ = send.send(ok); });
    recv.await.unwrap_or(false)
}

async fn review_launch_options(
    app: &AppHandle, services: &islet::services::AppServices,
    instance: Option<&islet::core::instances::Instance>, config: &islet::core::instances::LaunchConfig,
) -> CmdResult<()> {
    use islet::core::{i18n::pick, launch::approval};
    let id = instance.map(|i| i.id.as_str());
    config.validate().map_err(fail)?;
    if approval::approved(&services.paths, id, config).map_err(fail)? {
        return Ok(());
    }
    let scope = match instance {
        Some(i) => islet::tr!("世界 {:?} ({})", "World {:?} ({})", i.name, i.id),
        None => pick("所有世界的全局设置", "Global settings for all worlds").to_owned(),
    };
    let options = approval::fields(config).into_iter().filter(|(_, v)| !v.trim().is_empty())
        .map(|(label, value)| format!("{label}\n{value:?}")).collect::<Vec<_>>().join("\n\n");
    // Escape control characters and page long values. Only a complete review
    // of the backend snapshot can authorize it.
    const PAGE_CHARS: usize = 600;
    let page_count = options.chars().count().div_ceil(PAGE_CHARS);
    let mut chars = options.chars();
    for page in 1..=page_count {
        let details: String = chars.by_ref().take(PAGE_CHARS).collect();
        let message = islet::tr!(
            "{scope}\n以下高级设置可在本机运行程序。仅在你信任这些内容时确认。 ({page}/{page_count})\n\n{details}",
            "{scope}\nThese options can run programs on your computer. Confirm only if you trust these contents. ({page}/{page_count})\n\n{details}"
        );
        if !confirm(app, pick("授权高级启动选项", "Approve advanced launch options"), message).await {
            return Err(fail(AppError::new("launch_trust", pick("已取消高级启动授权。", "Advanced launch approval was cancelled."))));
        }
    }
    approval::remember(&services.paths, id, config).map_err(fail)
}

/// The interface language as resolved by the page (system follows the
/// WebView's locale); the backend writes its messages in it.
#[tauri::command]
pub fn set_language(language: Language) {
    islet::core::i18n::set_language(language);
}

/// Quits even though work is still running (the user confirmed it).
#[tauri::command]
pub fn quit_launcher(app: AppHandle) {
    use tauri::Manager;
    if app.state::<LauncherState>().services().running_instance_ids().is_empty() {
        crate::quit(&app);
    } else {
        // Even if the page has stale state, do not detach running games and
        // lose their logs. The tray can stop them or cancel the scheduled exit.
        crate::schedule_quit(&app);
    }
}

#[tauri::command]
pub fn quit_when_idle(app: AppHandle) {
    crate::schedule_quit(&app);
}

/// Read once by the page as it starts; later changes arrive as events.
#[tauri::command]
pub fn quit_scheduled() -> bool {
    crate::quit_is_scheduled()
}

#[tauri::command]
pub fn cancel_scheduled_quit(app: AppHandle) {
    crate::keep_running(&app);
}

/// The page reports unsaved edits, so quitting from the tray, the window or
/// the app menu asks about them instead of dropping them.
#[tauri::command]
pub fn set_unsaved_changes(unsaved: bool) {
    crate::set_unsaved_changes(unsaved);
}

/// Quits the way the tray does, once the page has saved or discarded its
/// edits; work still running asks again.
#[tauri::command]
pub fn request_quit(app: AppHandle, unsaved: bool) {
    crate::set_unsaved_changes(unsaved);
    crate::request_quit(&app);
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BootstrapSnapshot {
    #[serde(flatten)]
    pub snapshot: LocalSnapshot,
    pub quit_scheduled: bool,
    pub login_configured: bool,
    pub system_memory: SystemMemory,
    pub startup_launch: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub install_warning: Option<String>,
    pub work: RunningWork,
}

#[tauri::command]
pub async fn bootstrap(
    state: State<'_, LauncherState>,
    language: Option<Language>,
    startup: Option<bool>,
) -> CmdResult<BootstrapSnapshot> {
    if let Some(language) = language {
        islet::core::i18n::set_language(language);
    }
    let is_startup = startup.unwrap_or(false);
    if is_startup {
        crate::set_unsaved_changes(false);
    }
    let services = state.services();
    // The work first: what ends in between is in the snapshot then, and the
    // event that says so finds the work it is about.
    let work = services.running_work();
    let snapshot = services.snapshot();
    let login_configured = !snapshot.settings.effective_client_id().trim().is_empty();
    let total_mb = platform::total_memory_mb();
    let system_memory = SystemMemory {
        total_mb,
        recommended_mb: platform::recommended_memory_mb(total_mb, 0),
    };
    let startup_launch = if is_startup {
        crate::shortcut::take_startup_launch()
    } else {
        None
    };
    let install_warning = crate::self_update::install_warning();
    Ok(BootstrapSnapshot {
        snapshot,
        quit_scheduled: crate::quit_is_scheduled(),
        login_configured,
        system_memory,
        startup_launch,
        install_warning,
        work,
    })
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemMemory {
    pub total_mb: u64,
    pub recommended_mb: u32,
}

/// Physical memory and the automatic allocation. With an instance id the
/// recommendation counts that instance's mods, exactly as a launch would.
#[tauri::command]
pub async fn system_memory(
    state: State<'_, LauncherState>,
    id: Option<String>,
) -> CmdResult<SystemMemory> {
    let total_mb = platform::total_memory_mb();
    let mod_count = match id {
        Some(id) => {
            islet::core::paths::AppPaths::validate_instance_id(&id).map_err(fail)?;
            islet::services::instance_mod_count(&state.services().paths, &id)
        }
        None => 0,
    };
    Ok(SystemMemory {
        total_mb,
        recommended_mb: platform::recommended_memory_mb(total_mb, mod_count),
    })
}

/// Page errors (and the dev self-test) end up in the launcher log.
#[tauri::command]
pub fn frontend_log(level: String, message: String) {
    if level == "error" {
        tracing::error!(target: "web", "{message}");
    } else {
        tracing::info!(target: "web", "{message}");
    }
}

#[tauri::command]
pub async fn update_settings(
    app: AppHandle,
    state: State<'_, LauncherState>,
    settings: Settings,
) -> CmdResult<LocalSnapshot> {
    let services = state.services();
    let previous = services.settings.get();
    if previous.launch != settings.launch {
        review_launch_options(&app, &services, None, &settings.launch).await?;
    }
    let old_discord_id = previous.discord_application_id;
    let new_discord_id = settings.discord_application_id.clone();
    let result = services.update_settings(settings).map_err(fail);
    if result.is_ok() {
        crate::tray::wake_watcher();
    }
    result?;
    if old_discord_id != new_discord_id {
        let playing = services.running_instance_ids().first().and_then(|id| services.instances.get(id).ok());
        crate::presence::set(&new_discord_id, playing.as_ref().map(|i| (i.name.as_str(), i.version_id.as_str())));
    }
    Ok(services.snapshot())
}

#[tauri::command]
pub async fn storage_usage(state: State<'_, LauncherState>) -> CmdResult<manage::StorageUsage> {
    let services = state.services();
    blocking(move || Ok(services.storage_usage())).await
}

#[tauri::command]
pub async fn relocate_storage(state: State<'_, LauncherState>, destination: String) -> CmdResult<()> {
    let destination = blocking(move || files::take(files::Purpose::Storage, &PathBuf::from(destination))).await?;
    state
        .services()
        .relocate(destination)
        .map_err(fail)
}

/// A newer launcher release, when an update source is built in.
#[tauri::command]
pub async fn check_update(state: State<'_, LauncherState>) -> CmdResult<Option<islet::core::update::Release>> {
    let services = state.services();
    let client = services.http_client().map_err(fail)?;
    islet::core::update::check(&client, &services.paths, env!("CARGO_PKG_VERSION"))
        .await
        .map_err(|err| {
            tracing::warn!(
                code = err.code(),
                detail = ?err.detail_text(),
                "update check failed: {}",
                err.user_message()
            );
            fail(err)
        })
}

/// Downloads this computer's package of the newer release, checks its
/// SHA-256 and installs it:
/// - macOS: stages and swaps the `.app` in place, or opens the verified `.dmg`
///   with clear guidance when running from a read-only disk image / App Translocation.
/// - Windows: runs the NSIS updater in passive mode (`/P /UPDATE /R`) after
///   this process exits, or swaps the portable `.exe` in place with rollback.
/// - Linux: swaps the AppImage in place, or reveals other packages in their folder.
#[tauri::command]
pub async fn install_update(app: AppHandle, state: State<'_, LauncherState>) -> CmdResult<String> {
    use crate::self_update::{PrepareError, PrepareOutcome};
    use islet::core::i18n::pick;

    static INSTALL: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let _install = INSTALL.try_lock().map_err(|_| fail(AppError::new("update", pick("更新正在进行中。", "An update is already in progress."))))?;
    let services = state.services();
    if services.activity() != islet::services::Activity::Idle {
        return Err(fail(AppError::new(
            "update",
            pick("请先结束游戏和后台任务再更新。", "Finish games and background tasks before updating."),
        )));
    }
    let client = services.http_client().map_err(fail)?;
    // The address comes from the manifest again, never from the page.
    let release = islet::core::update::check(&client, &services.paths, env!("CARGO_PKG_VERSION"))
        .await
        .map_err(|err| {
            tracing::warn!(code = err.code(), detail = ?err.detail_text(), "update re-check failed: {}", err.user_message());
            fail(err)
        })?
        .ok_or_else(|| fail(AppError::new("update", pick("已经是最新版本。", "You're on the latest version."))))?;
    let package = release
        .package.as_ref()
        .ok_or_else(|| fail(AppError::new("update", pick("这个版本没有可以直接安装的更新包，请从下载页获取。", "This release has no package to install directly; get it from the download page."))))?;
    let file = islet::core::update::download(&client, &services.paths, package)
        .await
        .map_err(|err| {
            tracing::warn!(code = err.code(), detail = ?err.detail_text(), "update download failed: {}", err.user_message());
            fail(err)
        })?;
    tracing::info!(version = %release.version, path = %file.display(), "verified update package downloaded");

    let open_failed = |e: String| {
        tracing::warn!(detail = %e, "couldn't open or launch update package");
        fail(AppError::detail(
            "update",
            pick("无法打开更新包。", "Couldn't open the update package."),
            e,
        ))
    };
    let prepare_failed = |err: PrepareError| {
        tracing::warn!(detail = ?err.detail, "update preparation failed: {}", err.message);
        fail(match err.detail {
            Some(detail) => AppError::detail("update", err.message, detail),
            None => AppError::new("update", err.message),
        })
    };
    let open_or_reveal = |open_file: bool, message: String| -> CmdResult<String> {
        let opened = if open_file {
            app.opener()
                .open_path(file.to_string_lossy(), None::<&str>)
                .or_else(|err| {
                    tracing::warn!(error = %err, path = %file.display(), "open_path failed; falling back to reveal_item_in_dir");
                    app.opener().reveal_item_in_dir(&file)
                })
        } else {
            app.opener().reveal_item_in_dir(&file)
        };
        opened.map_err(|e| open_failed(e.to_string()))?;
        tracing::info!(open_file, path = %file.display(), "handed off update package for manual install");
        Ok(message)
    };

    if services.activity() != islet::services::Activity::Idle {
        return Err(fail(AppError::new(
            "update",
            pick("更新包已下载；请先结束游戏和后台任务再安装。", "Update downloaded; finish games and background tasks before installing."),
        )));
    }

    let outcome: Option<PrepareOutcome> = {
        #[cfg(windows)]
        {
            Some(crate::self_update::prepare_windows(&file).map_err(prepare_failed)?)
        }
        #[cfg(target_os = "macos")]
        {
            if file.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("dmg")) {
                Some(crate::self_update::prepare(&file, &services.paths.cache).await.map_err(prepare_failed)?)
            } else {
                None
            }
        }
        #[cfg(target_os = "linux")]
        {
            if file.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("appimage"))
                && std::env::var_os("APPIMAGE").is_some()
            {
                Some(crate::self_update::prepare_appimage(&file).map_err(prepare_failed)?)
            } else {
                None
            }
        }
        #[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
        {
            None
        }
    };

    release.check_fresh(&services.paths, env!("CARGO_PKG_VERSION")).map_err(fail)?;
    match outcome {
        Some(PrepareOutcome::Ready(mut helper)) => {
            if services.activity() != islet::services::Activity::Idle {
                return Err(fail(AppError::new(
                    "update",
                    pick("请先结束游戏和后台任务再安装更新。", "Finish games and background tasks before installing."),
                )));
            }
            helper.spawn().map_err(|e| open_failed(e.to_string()))?;
            tracing::info!(version = %release.version, "update helper started; quitting launcher to apply update");
            crate::quit(&app);
            Ok(String::new())
        }
        Some(PrepareOutcome::Manual { message, open_file }) => open_or_reveal(open_file, message),
        None => open_or_reveal(
            false,
            pick("更新包已下载，已在文件夹中显示。", "Update downloaded and shown in its folder.").into(),
        ),
    }
}

#[tauri::command]
pub async fn update_source() -> CmdResult<bool> {
    Ok(islet::core::update::source().is_some())
}

#[tauri::command]
pub async fn patch_notes(state: State<'_, LauncherState>) -> CmdResult<Vec<islet::core::news::PatchNote>> {
    let client = state.services().http_client().map_err(fail)?;
    islet::core::news::patch_notes(&client, 6).await.map_err(fail)
}

/// Folders the UI may reveal; paths are resolved here so the web side never
/// passes arbitrary locations to the system opener.
#[derive(Debug, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Location {
    DataDir,
    RecycleDir,
    GameDir { id: String },
    LogsDir { id: String },
    BackupsDir { id: String },
    World { id: String, folder: String },
    /// The mods, resourcepacks or shaderpacks folder; created when missing.
    ContentDir { id: String, content: ContentKind },
    ScreenshotsDir { id: String },
    /// One screenshot, opened in the system's image viewer.
    Screenshot { id: String, name: String },
    /// The pack friends import to join a world's server.
    ServerPack { id: String },
}

#[tauri::command]
pub async fn open_location(
    app: AppHandle,
    state: State<'_, LauncherState>,
    location: Location,
) -> CmdResult<()> {
    let services = state.services();
    let paths = &services.paths;
    let (path, label) = match location {
        Location::DataDir => (paths.root.clone(), islet::core::i18n::pick("数据目录", "Data folder")),
        Location::RecycleDir => (paths.root.join("recycle"), islet::core::i18n::pick("回收站目录", "Recycle folder")),
        Location::GameDir { id } => {
            let dirs = services.instance_paths(&id).map_err(fail)?;
            (PathBuf::from(dirs.game_dir), islet::core::i18n::pick("游戏目录", "Game folder"))
        }
        Location::LogsDir { id } => {
            let dirs = services.instance_paths(&id).map_err(fail)?;
            (PathBuf::from(dirs.log_dir), islet::core::i18n::pick("日志目录", "Logs folder"))
        }
        Location::BackupsDir { id } => {
            services.instance_paths(&id).map_err(fail)?;
            (paths.root.join("backups").join(id), islet::core::i18n::pick("备份目录", "Backups folder"))
        }
        Location::World { id, folder } => {
            services.instance_paths(&id).map_err(fail)?;
            (core_content::world_dir(paths, &id, &folder).map_err(fail)?, islet::core::i18n::pick("存档目录", "Save folder"))
        }
        Location::ContentDir { id, content } => {
            let dirs = services.instance_paths(&id).map_err(fail)?;
            let dir = PathBuf::from(dirs.game_dir).join(content.folder());
            std::fs::create_dir_all(&dir)
                .map_err(|error| fail(AppError::detail("open", islet::core::i18n::pick("无法创建目录。", "Couldn't create the folder."), error.to_string())))?;
            (dir, content.label())
        }
        Location::ScreenshotsDir { id } => {
            services.instance_paths(&id).map_err(fail)?;
            (screenshots::folder(paths, &id).map_err(fail)?, islet::core::i18n::pick("截图目录", "Screenshots folder"))
        }
        Location::Screenshot { id, name } => {
            services.instance_paths(&id).map_err(fail)?;
            (screenshots::file(paths, &id, &name).map_err(fail)?, islet::core::i18n::pick("截图", "Screenshot"))
        }
        Location::ServerPack { id } => {
            services.instance_paths(&id).map_err(fail)?;
            (paths.instance_dir(&id).join("server-pack"), islet::core::i18n::pick("好友用的整合包", "The pack for friends"))
        }
    };
    if !path.exists() {
        return Err(fail(AppError::new("not_found", islet::tr!("{label}还不存在", "{label} doesn't exist yet"))));
    }
    app.opener()
        .open_path(path.to_string_lossy(), None::<&str>)
        .map_err(|error| fail(AppError::detail("open", islet::core::i18n::pick("无法打开目录。", "Couldn't open the folder."), error.to_string())))
}

/// Only HTTPS web links (Microsoft login, Azure portal, mod pages) leave the app.
#[tauri::command]
pub async fn open_url(app: AppHandle, url: String) -> CmdResult<()> {
    let trimmed = url.trim();
    if !islet::core::util::is_safe_https_url(trimmed) {
        return Err(fail(AppError::new("open", islet::core::i18n::pick("不支持打开这个链接。", "This link can't be opened."))));
    }
    app.opener()
        .open_url(trimmed, None::<&str>)
        .map_err(|error| fail(AppError::detail("open", islet::core::i18n::pick("无法打开链接。", "Couldn't open the link."), error.to_string())))
}
