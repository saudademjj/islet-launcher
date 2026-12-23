mod accounts;
mod content;
mod install;
mod launch;
mod projects;
mod remote;
#[cfg(test)]
mod tests;

pub use remote::{DeployOptions, RemoteInfo, RemoteStatus};

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_channel::Sender;
use serde::Deserialize;
use tokio_util::sync::CancellationToken;

use crate::core::accounts::Account;
use crate::core::auth::MinecraftSession;
use crate::core::crash::Diagnosis;
use crate::core::error::{AppError, AppResult, ErrorPayload};
use crate::core::instances::{Instance, InstanceStore};
use crate::core::java::detect::JavaInstallation;
use crate::core::manage::{Cleanup, ItemKind};
use crate::core::mojang::manifest::VersionList;
use crate::core::mojang::version::VersionJson;
use crate::core::paths::AppPaths;
use crate::core::settings::{Settings, SettingsStore};

pub const DEFAULT_MEMORY_MB: u32 = 4096;
pub const DEFAULT_CONCURRENCY: usize = 8;
/// How long a stopped game gets to save and quit before it is ended.
const STOP_GRACE: Duration = Duration::from_secs(30);
/// A remembered Minecraft token is reused only while at least this much of
/// it is left, so it doesn't run out during the evening's game.
const SESSION_MARGIN: Duration = Duration::from_secs(8 * 60 * 60);
/// Busy keys for work that belongs to no single world. The page uses the same
/// names, see `operationKey` in `web/src/store/types.ts`.
/// Files every world shares: nothing else may run meanwhile.
pub const SHARED_FILES: &str = "shared-files";
/// A pack or game being imported, which has no world of its own yet.
pub const IMPORT_PACK: &str = "import-pack";
const STORAGE_MIGRATION: &str = "storage-migration";
const JAVA_DOWNLOAD: &str = "java-download";

/// Where a launch goes after the game starts.
#[derive(Debug, Clone, Copy)]
enum LaunchTarget<'a> {
    Title,
    World(&'a str),
    Server(&'a str),
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub version: String,
    pub data_dir: String,
    pub platform: String,
    pub arch: String,
    pub curseforge_configured: bool,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalSnapshot {
    pub settings: Settings,
    pub accounts: Vec<Account>,
    pub instances: Vec<Instance>,
    pub app_info: AppInfo,
    /// Grows with every snapshot: answers can reach the page in another order.
    pub revision: u64,
}

/// Work that goes on while the page loads again, for it to show and cancel.
/// What becomes of it arrives as events.
#[derive(Debug, Clone, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunningWork {
    /// Worlds being downloaded and the task that cancels each.
    pub installing: HashMap<String, String>,
    pub starting: Vec<String>,
    pub running: Vec<String>,
    pub finishing: Vec<String>,
    /// Background work by its key, and the task that cancels it if one can.
    pub operations: HashMap<String, Option<String>>,
    pub logins: Vec<LoginWork>,
}

/// A sign-in that goes on, and what its window shows once that is known.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoginWork {
    pub login_id: String,
    pub started: Option<LoginStartData>,
}

struct Login {
    cancel: CancellationToken,
    started: Option<LoginStartData>,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallProgressData {
    pub task_id: String,
    pub instance_id: String,
    pub stage: String,
    pub done: u64,
    pub total: u64,
    pub bytes: u64,
    pub total_bytes: u64,
    pub message: String,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoginStartData {
    pub login_id: String,
    pub mode: String,
    pub authorize_url: Option<String>,
    pub user_code: Option<String>,
    pub verification_uri: Option<String>,
    pub expires_in: Option<u64>,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstancePaths {
    pub game_dir: String,
    pub log_dir: String,
}

/// Crash findings plus a bounded excerpt the UI can copy into a bug report.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CrashAnalysis {
    pub diagnoses: Vec<Diagnosis>,
    pub excerpt: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Activity {
    Idle,
    /// Only games are running; the launcher can wait for them out of sight.
    Playing,
    /// Downloads, installs or file work that quitting would interrupt.
    Working,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LoginMode {
    Browser,
    Device,
}

/// Serialized for the web UI as `{ type, data }` with camelCase names.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(
    tag = "type",
    content = "data",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum UiEvent {
    /// Background work ended. `key` is the world it was for, or one of the
    /// keys for other work such as `SHARED_FILES`.
    /// `task` is the id its start gave, for the page to tell this end from
    /// that of the next work under the same key.
    OperationComplete {
        key: String,
        task: Option<String>,
        result: Result<String, ErrorPayload>,
    },
    /// The last game's saves are being backed up and its post-exit command
    /// runs; the world is busy until `active` turns false.
    WrappingUp { instance_id: String, active: bool },
    /// What a launch is waiting for before the game starts, and bytes when
    /// something is downloading.
    LaunchProgress {
        instance_id: String,
        stage: String,
        done: u64,
        total: u64,
    },
    /// A world's server being uploaded: the stage, and bytes or seconds.
    RemoteProgress {
        instance_id: String,
        stage: String,
        done: u64,
        total: u64,
    },
    /// A shortcut asked to start this world.
    LaunchRequest { instance_id: String },
    /// The window was closed while work was still running or edits were
    /// unsaved; the page asks about the edits, then whether to quit anyway.
    QuitRequested,
    /// Quitting once work finishes was scheduled or cancelled.
    QuitScheduled { scheduled: bool },
    Versions(Result<VersionList, ErrorPayload>),
    JavaRuntimes(Vec<JavaInstallation>),
    LoaderVersions {
        key: String,
        result: Result<Vec<crate::core::loaders::LoaderVersion>, ErrorPayload>,
    },
    ModSearch {
        key: String,
        result: Result<crate::core::modrinth::SearchResults, ErrorPayload>,
    },
    ModVersions {
        key: String,
        result: Result<Vec<crate::core::modrinth::ModVersion>, ErrorPayload>,
    },
    StorageChanged(Result<PathBuf, ErrorPayload>),
    InstallProgress(InstallProgressData),
    InstallComplete {
        task_id: String,
        instance_id: String,
        version_id: String,
    },
    InstallError {
        task_id: String,
        instance_id: String,
        error: ErrorPayload,
    },
    LaunchStarted {
        instance_id: String,
        pid: u32,
    },
    LaunchLog {
        instance_id: String,
        line: String,
        stream: String,
    },
    LaunchExit {
        instance_id: String,
        code: Option<i32>,
        success: bool,
    },
    LaunchError {
        instance_id: String,
        error: ErrorPayload,
    },
    /// A launch was given up before it began, as when its options weren't
    /// approved. The call that asked for it says why; this is for a page
    /// that was loaded again since.
    LaunchDropped { instance_id: String },
    AccountsChanged(Vec<Account>),
    LoginStarted(LoginStartData),
    LoginComplete {
        login_id: String,
        account: Account,
    },
    LoginError {
        login_id: String,
        error: ErrorPayload,
    },
}

#[derive(Debug, Clone, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum FileOperation {
    Duplicate,
    Backup,
    RestoreBackup { path: PathBuf },
    RestoreDeleted,
    AddMods { paths: Vec<PathBuf> },
    ToggleMod { name: String },
    /// Several mods on or off at once.
    SetMods { names: Vec<String>, enabled: bool },
    /// Several mods to the recycle bin at once.
    RecycleMods { names: Vec<String> },
    ImportPack { path: PathBuf },
    /// Downloads a version of an online modpack, then imports it.
    InstallModpack { version: String },
    /// Moves a mod, pack, save or datapack to the recycle bin.
    Recycle {
        #[serde(rename = "item")]
        kind: ItemKind,
        name: String,
        save: Option<String>,
    },
    AddPacks {
        #[serde(rename = "item")]
        kind: ItemKind,
        paths: Vec<PathBuf>,
    },
    AddDatapacks { save: String, paths: Vec<PathBuf> },
    RenameSave { folder: String, name: String },
    BackupSave { folder: String },
    RestoreSave { folder: String, backup: PathBuf },
    ImportSave { path: PathBuf },
    ExportSave { folder: String, destination: PathBuf },
    /// Empties the recycle bin: one recycled world, or all of it.
    PurgeRecycle { only: Option<String> },
    Clean { target: Cleanup },
    /// A newer version of the pack this world came from.
    UpdatePack { path: PathBuf },
    /// A newer online version (Modrinth or `cf:` id) of the pack this world
    /// was installed from.
    UpdateModpackOnline { version: String },
    /// The world as a Modrinth pack (.mrpack).
    ExportPack { destination: PathBuf, options: crate::core::modpacks::ExportOptions },
    /// The world as a dedicated server in an empty folder.
    ExportServer { destination: PathBuf, options: crate::core::server_pack::ServerOptions },
    /// Builds the server and runs it on the world's own host.
    DeployServer { options: DeployOptions },
    /// Fetches the mods a server needs that the world lacks.
    FixServerMods { address: String },
    /// A game from another launcher (a version folder or Prism instance).
    ImportGame { source: PathBuf },
    /// Another game version, after backing up every save: opening a save in
    /// an older version can break it.
    ChangeVersion { version_id: String, version_type: String },
    /// Takes back the latest mod install or update.
    UndoModUpdate,
}

impl FileOperation {
    /// Operations that can take minutes on the network. The others finish
    /// soon, and stopping them halfway would leave files half changed.
    fn cancellable(&self) -> bool {
        matches!(
            self,
            Self::ImportPack { .. } | Self::UpdatePack { .. } | Self::InstallModpack { .. } | Self::UpdateModpackOnline { .. } | Self::ExportServer { .. } | Self::DeployServer { .. } | Self::FixServerMods { .. }
        )
    }
}

pub struct AppServices {
    pub paths: AppPaths,
    pub settings: SettingsStore,
    pub accounts: crate::core::accounts::AccountStore,
    pub instances: InstanceStore,
    http: Mutex<Option<reqwest::Client>>,
    runtime: Option<tokio::runtime::Runtime>,
    events: Sender<UiEvent>,
    tasks: Mutex<HashMap<String, CancellationToken>>,
    logins: Mutex<HashMap<String, Login>>,
    launches: Mutex<HashMap<String, u32>>,
    /// Those of them that run through the player's wrapper command.
    wrapped: Mutex<HashMap<String, Arc<crate::core::process::Wrapped>>>,
    /// Minecraft sessions of Microsoft accounts and when to stop reusing
    /// them. Outside of memory they are kept in the system keychain only,
    /// never in a file.
    sessions: Mutex<HashMap<String, (MinecraftSession, std::time::Instant)>>,
    /// Launches still being prepared; cancelling the token stops one before
    /// the game starts.
    starting: Mutex<HashMap<String, CancellationToken>>,
    installing: Mutex<HashMap<String, String>>,
    /// Worlds whose files are being worked on, and keys for other work.
    operations: Mutex<HashSet<String>>,
    /// Those of `operations` that end with an event, and the task that
    /// cancels each: the ones the page shows.
    shown: Mutex<HashMap<String, Option<String>>>,
    /// Worlds whose game has ended but whose saves are still being backed up
    /// or whose post-exit command still runs.
    finishing: Mutex<HashSet<String>>,
    finished: tokio::sync::Notify,
    /// Held while something is checked to be free and marked busy, so two
    /// requests at once can't both pass the check.
    claims: Mutex<()>,
    /// The data has moved to another folder, where other services took over:
    /// whoever still holds these may not start or change anything.
    moved: AtomicBool,
    /// Sign-ins that are renewing an account's tokens.
    signing_in: AtomicUsize,
    /// How often each account was removed or signed in again, held while its
    /// tokens are written: a slow renewal must not bring back what the player
    /// has replaced or removed meanwhile.
    credentials: Mutex<HashMap<String, u64>>,
    /// One renewal at a time for each account; the next one finds its result.
    renewals: Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>,
    /// Passwords of worlds' servers for this session, by world id.
    remote_config: Mutex<()>,
    remote_secrets: Mutex<HashMap<String, String>>,
}

impl AppServices {
    pub fn new(paths: AppPaths, events: Sender<UiEvent>) -> AppResult<Arc<Self>> {
        let settings = SettingsStore::load(paths.settings_file())?;
        let accounts = crate::core::accounts::AccountStore::load(paths.accounts_file())?;
        let instances = InstanceStore::load(paths.clone())?;
        crate::core::java::detect::init_disk_cache(paths.cache.join("java-inspect.json"));
        if let Err(error) = crate::core::net::configure(&settings.get()) {
            tracing::warn!(error = %error, "the saved proxy is invalid; using the system's");
        }
        let workers = std::thread::available_parallelism()
            .map_or(2, |n| n.get().clamp(2, 4));
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(workers)
            .thread_name("islet-worker")
            .enable_all()
            .build()
            .map_err(|err| {
                AppError::detail("runtime", crate::core::i18n::pick("启动后台任务运行时失败。", "Couldn't start the background task runtime."), err.to_string())
            })?;

        Ok(Arc::new(Self {
            paths,
            settings,
            accounts,
            instances,
            http: Mutex::new(None),
            runtime: Some(runtime),
            events,
            tasks: Mutex::new(HashMap::new()),
            logins: Mutex::new(HashMap::new()),
            launches: Mutex::new(HashMap::new()),
            wrapped: Mutex::new(HashMap::new()),
            sessions: Mutex::new(HashMap::new()),
            starting: Mutex::new(HashMap::new()),
            installing: Mutex::new(HashMap::new()),
            operations: Mutex::new(HashSet::new()),
            shown: Mutex::new(HashMap::new()),
            finishing: Mutex::new(HashSet::new()),
            finished: tokio::sync::Notify::new(),
            claims: Mutex::new(()),
            moved: AtomicBool::new(false),
            signing_in: AtomicUsize::new(0),
            credentials: Mutex::new(HashMap::new()),
            renewals: Mutex::new(HashMap::new()),
            remote_config: Mutex::new(()),
            remote_secrets: Mutex::new(HashMap::new()),
        }))
    }

    pub fn send(&self, event: UiEvent) {
        let _ = self.events.try_send(event);
    }

    /// Build the TLS client on the first network operation. Loading the
    /// system root store takes ~80 ms on macOS, and most launches never touch
    /// the network before the user starts a download or signs in.
    /// The shared HTTP client, for commands that talk to the network directly.
    pub fn http_client(&self) -> AppResult<reqwest::Client> {
        self.http()
    }

    fn http(&self) -> AppResult<reqwest::Client> {
        let mut guard = lock(&self.http);
        if let Some(client) = guard.as_ref() {
            return Ok(client.clone());
        }
        // No overall timeout: a large file on a slow line can take longer
        // than any fixed limit. A stalled connection fails on the read
        // timeout instead, and the download resumes from where it stopped.
        let client = crate::core::net::builder()
            .connect_timeout(Duration::from_secs(15))
            .read_timeout(Duration::from_secs(30))
            .pool_idle_timeout(Duration::from_secs(60))
            .pool_max_idle_per_host(32)
            .tcp_nodelay(true)
            .http2_adaptive_window(true)
            .build()
            .map_err(|err| AppError::detail("http", crate::core::i18n::pick("初始化网络客户端失败。", "Couldn't set up the network client."), err.to_string()))?;
        *guard = Some(client.clone());
        Ok(client)
    }

    pub fn running_instance_ids(&self) -> Vec<String> { lock(&self.launches).keys().cloned().collect() }

    pub fn running_work(&self) -> RunningWork {
        // One lock at a time, in the order work moves through them: a launch
        // enters `launches` before it leaves `starting`, and a game that ends
        // enters `finishing` before it leaves `launches`.
        let starting: Vec<String> = lock(&self.starting).keys().cloned().collect();
        let running = self.running_instance_ids();
        RunningWork {
            installing: lock(&self.installing).clone(),
            starting: starting.into_iter().filter(|id| !running.contains(id)).collect(),
            running,
            finishing: lock(&self.finishing).iter().cloned().collect(),
            operations: lock(&self.shown).clone(),
            logins: lock(&self.logins)
                .iter()
                .filter(|(_, login)| !login.cancel.is_cancelled())
                .map(|(id, login)| LoginWork { login_id: id.clone(), started: login.started.clone() })
                .collect(),
        }
    }

    /// What quitting now would cut short.
    pub fn activity(&self) -> Activity {
        // One lock at a time: other code takes them in other orders.
        let working = !lock(&self.installing).is_empty();
        let working = working || !lock(&self.operations).is_empty();
        let working = working || !lock(&self.starting).is_empty();
        let working = working || self.signing_in.load(Ordering::SeqCst) > 0;
        // Read after `launches`: a game that ends is marked as finishing
        // before it leaves that table, so there is no idle moment between.
        let playing = !lock(&self.launches).is_empty();
        if working || !lock(&self.finishing).is_empty() {
            Activity::Working
        } else if playing {
            Activity::Playing
        } else {
            Activity::Idle
        }
    }

    /// Whether this world can be changed or started: other worlds may be busy.
    pub fn ensure_idle(&self, id: &str) -> AppResult<()> {
        self.ensure_free(id)?;
        if lock(&self.finishing).contains(id) {
            return Err(AppError::new(
                "instance_busy",
                crate::core::i18n::pick("上一局游戏还在收尾（备份存档或运行退出后命令），请稍等片刻。", "The last game is still wrapping up (backing up saves or running the post-exit command); try again in a moment."),
            ));
        }
        Ok(())
    }

    /// Like `ensure_idle`, except that the last game may still be wrapping
    /// up: a launch waits for that by itself.
    fn ensure_free(&self, id: &str) -> AppResult<()> {
        self.ensure_here()?;
        // A launch enters `launches` before it leaves `starting`, so this
        // order can't miss it in between.
        let busy = lock(&self.starting).contains_key(id);
        let busy = busy || lock(&self.launches).contains_key(id);
        let busy = busy || lock(&self.installing).contains_key(id);
        let busy = busy || {
            let operations = lock(&self.operations);
            [id, SHARED_FILES, STORAGE_MIGRATION].iter().any(|key| operations.contains(*key))
        };
        if busy {
            return Err(AppError::new(
                "instance_busy",
                crate::core::i18n::pick("请先停止游戏，并等待下载或文件操作完成。", "Stop the game and wait for downloads or file work to finish first."),
            ));
        }
        Ok(())
    }

    /// Marks a world (or another key) busy until the guard is dropped. Every
    /// change to a world's files holds this for as long as it takes.
    pub fn claim(self: &Arc<Self>, key: &str) -> AppResult<Busy> {
        let _claim = lock(&self.claims);
        self.ensure_idle(key)?;
        Ok(self.busy(key))
    }

    /// The same for work that needs everything else to be idle.
    fn claim_all(self: &Arc<Self>, key: &str) -> AppResult<Busy> {
        let _claim = lock(&self.claims);
        self.ensure_all_idle()?;
        Ok(self.busy(key))
    }

    /// Makes a world that is busy from the moment anything else can see it.
    fn create_busy(self: &Arc<Self>, name: &str, version_id: &str, version_type: &str) -> AppResult<(Instance, Busy)> {
        let _claim = lock(&self.claims);
        self.ensure_storage_idle()?;
        let instance = self.instances.create(name, version_id, version_type)?;
        let busy = self.busy(&instance.id);
        Ok((instance, busy))
    }

    fn busy(self: &Arc<Self>, key: &str) -> Busy {
        lock(&self.operations).insert(key.to_string());
        Busy { services: self.clone(), key: key.to_string() }
    }

    /// A task the page can cancel by its id.
    fn new_task(&self) -> (String, CancellationToken) {
        let id = uuid::Uuid::new_v4().to_string();
        let cancel = CancellationToken::new();
        lock(&self.tasks).insert(id.clone(), cancel.clone());
        (id, cancel)
    }

    /// Notes work that ends with an event, see `shown`.
    fn show(&self, busy: &Busy, task: Option<&str>) {
        lock(&self.shown).insert(busy.key.clone(), task.map(str::to_string));
    }

    /// Frees the world, then tells the page: it may start the next thing on
    /// that world right away.
    fn finish_operation(&self, busy: Busy, task: Option<&str>, result: AppResult<String>) {
        let key = busy.key.clone();
        drop(busy);
        if let Some(task) = task {
            lock(&self.tasks).remove(task);
        }
        self.send(UiEvent::OperationComplete { key, task: task.map(str::to_string), result: result.map_err(|e| e.to_payload()) });
    }

    pub fn snapshot(&self) -> LocalSnapshot {
        // Shared by all services: they are replaced when the data moves.
        static REVISION: Mutex<u64> = Mutex::new(0);
        let mut revision = lock(&REVISION);
        *revision += 1;
        LocalSnapshot {
            revision: *revision,
            settings: self.settings.get(),
            accounts: self.accounts.list(),
            instances: self.instances.list(),
            app_info: AppInfo {
                version: env!("CARGO_PKG_VERSION").to_string(),
                data_dir: self.paths.root.display().to_string(),
                platform: std::env::consts::OS.to_string(),
                arch: std::env::consts::ARCH.to_string(),
                curseforge_configured: crate::core::settings::Settings::has_builtin_curseforge(),
            },
        }
    }

    /// Whether the data is still in this folder, see `moved`.
    fn ensure_here(&self) -> AppResult<()> {
        if self.moved.load(Ordering::SeqCst) {
            return Err(AppError::new("storage", crate::core::i18n::pick("数据已经迁移到新目录，请再试一次；如果仍然不行，请重启启动器。", "The data has moved to its new folder; try again, and restart the launcher if that doesn't help.")));
        }
        Ok(())
    }

    fn ensure_storage_idle(&self) -> AppResult<()> {
        self.ensure_here()?;
        if lock(&self.operations).contains(STORAGE_MIGRATION) {
            return Err(AppError::new("storage", crate::core::i18n::pick("正在迁移数据，请等待完成。", "Data is being moved; wait for it to finish.")));
        }
        Ok(())
    }

    /// For a short change to what the launcher notes about worlds, accounts
    /// or itself: its data isn't moved while the guard lives.
    fn stay_here(&self) -> AppResult<std::sync::MutexGuard<'_, ()>> {
        let claim = lock(&self.claims);
        self.ensure_storage_idle()?;
        Ok(claim)
    }

    pub fn update_settings(&self, settings: Settings) -> AppResult<Settings> {
        let _here = self.stay_here()?;
        settings.launch.validate()?;
        crate::core::net::check(&settings)?;
        let previous = self.settings.get();
        if settings.java_path != previous.java_path {
            crate::core::java::detect::validate_setting(&self.paths, settings.java_path.as_deref())?;
        }
        crate::core::launch::approval::check_change(&self.paths, None, &previous.launch, &settings.launch)?;
        let saved = self.settings.update(|current| *current = settings)?;
        crate::core::net::configure(&saved)?;
        // Only rebuild the pooled HTTP client (and reload OS TLS roots) when
        // the proxy route actually changed.
        if previous.proxy_mode != saved.proxy_mode || previous.proxy_url != saved.proxy_url {
            *lock(&self.http) = None;
        }
        Ok(saved)
    }

    fn ensure_all_idle(&self) -> AppResult<()> {
        self.ensure_here()?;
        let busy = self.activity() != Activity::Idle || !lock(&self.logins).is_empty();
        if busy {
            return Err(AppError::new(
                "busy",
                crate::core::i18n::pick("请等待任务完成，并先关闭正在运行的游戏。", "Wait for tasks to finish and close any running game first."),
            ));
        }
        Ok(())
    }

    pub fn reopen(&self, root: PathBuf) -> AppResult<Arc<Self>> {
        Self::new(AppPaths::from_root(root)?, self.events.clone())
    }

    fn spawn_task<F>(&self, future: F)
    where
        F: std::future::Future<Output = ()> + Send + 'static,
    {
        if let Some(runtime) = &self.runtime {
            runtime.spawn(future);
        }
    }
}

/// Work on a world's files, or under another key; the key is free again when
/// this is dropped.
pub struct Busy {
    services: Arc<AppServices>,
    key: String,
}

impl Drop for Busy {
    fn drop(&mut self) {
        lock(&self.services.shown).remove(&self.key);
        lock(&self.services.operations).remove(&self.key);
    }
}

impl Drop for AppServices {
    fn drop(&mut self) {
        if let Some(runtime) = self.runtime.take() {
            runtime.shutdown_background();
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Bytes for a message: "1.2 GB", "340 MB".
pub fn human_bytes(bytes: u64) -> String {
    let mb = bytes as f64 / 1024.0 / 1024.0;
    if mb >= 1024.0 {
        format!("{:.1} GB", mb / 1024.0)
    } else if mb >= 10.0 {
        format!("{mb:.0} MB")
    } else {
        format!("{mb:.1} MB")
    }
}

pub fn instance_mod_count(paths: &AppPaths, instance_id: &str) -> usize {
    let Ok(entries) = std::fs::read_dir(paths.instance_game_dir(instance_id).join("mods")) else {
        return 0;
    };
    entries
        .flatten()
        .filter(|entry| {
            entry.file_type().is_ok_and(|kind| kind.is_file())
                && entry
                    .file_name()
                    .to_string_lossy()
                    .to_ascii_lowercase()
                    .ends_with(".jar")
        })
        .count()
}

fn load_version(paths: &AppPaths, instance: &Instance) -> AppResult<VersionJson> {
    let profile = paths.instance_dir(&instance.id).join("launch-version.json");
    let path = if profile.is_file() {
        profile
    } else {
        if instance.loader != "vanilla" {
            return Err(AppError::new(
                "version_missing",
                crate::core::i18n::pick("加载器配置丢失，请使用校验并修复。", "The loader profile is missing; use Verify and repair."),
            ));
        }
        paths.version_json(&instance.version_id)
    };
    let bytes = std::fs::read(&path)
        .map_err(|_| AppError::new("version_missing", crate::core::i18n::pick("版本文件不存在，请先下载这个世界。", "The version file is missing; install this world first.")))?;
    serde_json::from_slice(&bytes)
        .map_err(|err| AppError::detail("version_json", crate::core::i18n::pick("读取版本配置失败。", "Couldn't read the version profile."), err.to_string()))
}
