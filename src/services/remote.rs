//! A world's server on the player's own Linux host: connecting, uploading,
//! and keeping it running. See `core::remote` for the pieces.
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;

use super::{AppServices, Busy, UiEvent, lock};
use crate::core::download::{cancelled_error, unless_cancelled};
use crate::core::error::{AppError, AppResult};
use crate::core::i18n::pick;
use crate::core::remote::{self, Ended, Probe, Session, State, Switch, Target};
use crate::core::servers::ServerStatus;

/// What the dialog needs to show a world's server.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteInfo {
    pub target: Option<Target>,
    pub has_secret: bool,
    /// A folder on the host for a new server.
    pub default_dir: String,
    /// The pack friends import, from the last upload.
    pub pack: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DeployOptions {
    pub accept_eula: bool,
    /// A save that becomes the server's world on the first upload.
    pub world: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteStatus {
    pub state: State,
    pub address: String,
    /// The server as friends see it, when it answers.
    pub ping: Option<ServerStatus>,
}

/// Bind a password or private-key passphrase to the verified host and login.
fn secret_key(id: &str, target: &Target) -> Option<String> {
    use sha2::{Digest, Sha256};
    let pin = target.fingerprint.as_deref().filter(|pin| !pin.is_empty())?;
    let fields = (&target.host, target.port, &target.user, &target.auth, &target.key_path, pin);
    let digest = Sha256::digest(serde_json::to_vec(&fields).ok()?);
    Some(format!("ssh:{id}:{}", hex::encode(digest)))
}

fn same_endpoint(a: &Target, b: &Target) -> bool {
    a.host == b.host && a.port == b.port
}

fn config_changed() -> AppError {
    AppError::new("remote_changed", pick("服务器设置已变更，请重新打开后再试。", "The server settings changed. Reopen them and try again."))
}

fn not_set_up() -> AppError {
    AppError::new("remote_missing", pick("这个世界还没有连接云服务器。", "This world has no server connected yet."))
}

/// Runs a step of a deployment to its end unless it is cancelled first. For
/// blocking threads.
fn step<T>(cancel: &CancellationToken, future: impl Future<Output = AppResult<T>>) -> AppResult<T> {
    tokio::runtime::Handle::current().block_on(unless_cancelled(cancel, future))
}

/// The folder the friends' pack is kept in.
fn pack_dir(services: &AppServices, id: &str) -> PathBuf {
    services.paths.instance_dir(id).join("server-pack")
}

fn upload_busy() -> AppError {
    AppError::new("remote_busy", pick("服务器上还有一次更新在进行，等它完成再试。", "Another update is still running on the server; wait for it to finish."))
}

/// For when nothing says how a switch ended.
fn unknown_end() -> AppError {
    AppError::new("remote", pick("还不知道服务器上的更新结果。它会自己做完，不成功就恢复原来的服务器。过一会儿看看服务器的状态，需要时再更新一次。", "The result of the update on the server isn't known yet. The server finishes it by itself, or has the old server back. Check its state in a while, and update again if needed."))
}

/// What to tell the player when a switch didn't end with the new server.
fn switch_error(switch: &Switch, update: bool) -> Option<AppError> {
    let untouched = match switch.at.as_str() {
        "lock" if switch.detail.contains(remote::UPLOAD_BUSY) => return Some(upload_busy()),
        "" | "lock" => Some(pick("上传没能开始替换，服务器没有改动。", "The files couldn't begin to change places; the server is unchanged.")),
        "changed" => Some(pick("准备期间，这台服务器被另一次更新改动了，所以这次没有进行。请再试一次。", "Another update changed the server while this one was prepared, so this one wasn't made. Try again.")),
        _ => None,
    };
    if switch.ended == Some(Ended::Failed)
        && let Some(message) = untouched
    {
        return Some(AppError::detail("remote", message, switch.detail.clone()));
    }
    let failed = match switch.at.as_str() {
        "stop" => pick("没能确认服务器已经停止，更新没有进行。", "Couldn't make sure the server stopped, so it wasn't updated."),
        "backup" => pick("更新前备份存档失败。", "Backing up the world before the update failed."),
        "configure" => pick("设置服务器失败。", "Couldn't set the server up."),
        "start" => pick("服务器启动失败。", "The server didn't start."),
        _ => pick("替换服务器文件失败。", "Couldn't replace the server's files."),
    };
    let detail = format!("{failed}\n{}", switch.detail);
    match switch.ended {
        Some(Ended::Ok) => None,
        Some(Ended::Cancelled) => Some(cancelled_error()),
        Some(Ended::Failed) if update => Some(AppError::detail("remote", pick("更新没有成功，已经恢复成原来的服务器。", "The update didn't work; the old server is back."), detail)),
        Some(Ended::Failed) => Some(AppError::detail("remote", failed, switch.detail.clone())),
        Some(Ended::Stuck | Ended::Gone) | None => Some(AppError::detail(
            "remote",
            pick("更新没有成功，也没能恢复原来的服务器，它可能停着。再更新一次，会先恢复再更新。", "The update didn't work and the old server couldn't be put back; it may be stopped. Update again: that restores it first."),
            detail,
        )),
    }
}

impl AppServices {
    fn remote_secret(&self, id: &str, target: &Target) -> Option<String> {
        let key = secret_key(id, target)?;
        if let Some(secret) = lock(&self.remote_secrets).get(&key) {
            return Some(secret.clone());
        }
        crate::core::keychain::load_secret(&key)
    }

    /// Keeps a host for one upload, backup or start at a time, whichever
    /// world asks: two worlds can share a host, and even a folder on it.
    fn claim_host(self: &Arc<Self>, target: &Target) -> AppResult<Busy> {
        // The host key tells hosts apart better than their names.
        let host = target.fingerprint.clone().unwrap_or_else(|| format!("{}:{}", target.host, target.port));
        self.claim(&format!("host:{host}")).map_err(|error| match error.code() {
            "instance_busy" => AppError::new("remote_busy", pick("这台服务器正在上传、备份或启停，请等它完成。", "This server is busy with an upload, a backup, a start or a stop; wait for it to finish.")),
            _ => error,
        })
    }

    fn remove_remote_secret(&self, key: &str) {
        lock(&self.remote_secrets).remove(key);
        crate::core::keychain::delete_secret(key);
    }

    // Serialize the compare and write, without holding a lock during SSH or a dialog.
    fn save_remote_target(&self, id: &str, previous: Option<&Target>, target: &Target) -> AppResult<()> {
        let _guard = lock(&self.remote_config);
        if remote::load(&self.paths, id).as_ref() != previous {
            return Err(config_changed());
        }
        remote::save(&self.paths, id, target)
    }

    pub fn remote_info(&self, id: &str) -> AppResult<RemoteInfo> {
        let instance = self.instances.get(id)?;
        let pack = std::fs::read_dir(pack_dir(self, id))
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .find(|path| path.extension().is_some_and(|e| e == "mrpack"))
            .map(|path| path.display().to_string());
        let target = remote::load(&self.paths, id);
        Ok(RemoteInfo {
            has_secret: target.as_ref().is_some_and(|t| self.remote_secret(id, t).is_some()),
            target,
            default_dir: remote::default_dir(&instance.name, id),
            pack,
        })
    }

    async fn remote_session(&self, id: &str) -> AppResult<(Target, Session)> {
        let target = remote::load(&self.paths, id).ok_or_else(not_set_up)?;
        let session = Session::connect(&target, self.remote_secret(id, &target).as_deref()).await?;
        Ok((target, session))
    }

    /// Connects with these settings and looks around the host. On success
    /// the settings, the host key and the password are kept for the world.
    pub async fn remote_connect<F: Future<Output = bool>>(
        &self, id: &str, mut target: Target, secret: Option<String>, confirm: impl FnOnce(String) -> F,
    ) -> AppResult<Probe> {
        self.instances.get(id)?;
        target.validate()?;
        let previous = remote::load(&self.paths, id);
        let same_host = previous.as_ref().filter(|p| same_endpoint(p, &target));
        target.fingerprint = same_host.and_then(|p| p.fingerprint.clone()).filter(|pin| !pin.is_empty());
        target.deployed_at = same_host.filter(|p| p.user == target.user && p.dir == target.dir).and_then(|p| p.deployed_at);
        let secret = secret.filter(|s| !s.is_empty()).or_else(|| self.remote_secret(id, &target));
        if target.auth == "password" && secret.is_none() {
            return Err(AppError::new("remote_password", pick("请为这台服务器和账号重新输入 SSH 密码。", "Enter the SSH password for this server and account.")));
        }
        let changed_login = same_host.is_some_and(|p| p.user != target.user || p.auth != target.auth || p.key_path != target.key_path);
        let session = Session::connect_confirmed(&target, secret.as_deref(), changed_login, confirm).await?;
        let probe = remote::parse_probe(&session.run_ok(&remote::probe_script(&target.dir), "无法读取服务器信息。", "Couldn't look around the server.").await?);
        target.fingerprint = Some(session.fingerprint.clone());
        session.close().await;
        if probe.os != "Linux" {
            return Err(AppError::detail("remote", pick("目前只支持 Linux 服务器。", "Only Linux servers are supported for now."), probe.os));
        }
        let _guard = lock(&self.remote_config);
        if remote::load(&self.paths, id) != previous {
            return Err(config_changed());
        }
        remote::save(&self.paths, id, &target)?;
        let key = secret_key(id, &target).expect("authenticated host has a fingerprint");
        if let Some(old) = previous.as_ref().and_then(|p| secret_key(id, p)).filter(|old| old != &key) {
            self.remove_remote_secret(&old);
        }
        crate::core::keychain::delete_secret(&format!("ssh:{id}"));
        if let Some(secret) = secret {
            if let Err(error) = crate::core::keychain::save_secret(&key, &secret) {
                tracing::warn!(%error, "the server password stays in memory only");
            }
            lock(&self.remote_secrets).insert(key, secret);
        }
        Ok(probe)
    }

    /// Keeps the pack friends import, in place of the last one.
    fn keep_pack(&self, id: &str, file: &Path) -> AppResult<PathBuf> {
        let dir = pack_dir(self, id);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir)?;
        let kept = dir.join(file.file_name().unwrap_or_default());
        std::fs::rename(file, &kept).or_else(|_| std::fs::copy(file, &kept).map(|_| ()))?;
        Ok(kept)
    }

    /// Changes how a deployed server is kept (memory, port, schedule…)
    /// without uploading it again.
    pub async fn remote_settings(self: &Arc<Self>, id: &str, target: Target) -> AppResult<()> {
        let previous = remote::load(&self.paths, id).ok_or_else(not_set_up)?;
        let mut saved = previous.clone();
        saved.memory_mb = target.memory_mb;
        saved.game_port = target.game_port;
        saved.online_mode = true;
        saved.address = target.address;
        saved.autostart = target.autostart;
        saved.daily_backup = target.daily_backup;
        saved.keep_backups = target.keep_backups;
        saved.validate()?;
        let _busy = self.claim_host(&saved)?;
        if saved.deployed_at.is_some() {
            let session = Session::connect(&saved, self.remote_secret(id, &saved).as_deref()).await?;
            let result = session.run_ok(&format!("{}&& {} && {}", remote::cd(&saved.dir), remote::configure_script(&saved), remote::schedule_script(&saved)), "改设置失败。", "Couldn't change the settings.").await;
            session.close().await;
            result?;
        }
        self.save_remote_target(id, Some(&previous), &saved)
    }

    pub fn remote_forget(&self, id: &str, expected: &Target) -> AppResult<()> {
        let _guard = lock(&self.remote_config);
        if remote::load(&self.paths, id).as_ref() != Some(expected) {
            return Err(config_changed());
        }
        remote::forget(&self.paths, id)?;
        if let Some(key) = secret_key(id, expected) {
            self.remove_remote_secret(&key);
        }
        crate::core::keychain::delete_secret(&format!("ssh:{id}"));
        Ok(())
    }

    pub async fn remote_status(&self, id: &str) -> AppResult<RemoteStatus> {
        let (target, session) = self.remote_session(id).await?;
        let text = session.run_ok(&format!("{}&& sh islet.sh status", remote::cd(&target.dir)), "读取服务器状态失败。", "Couldn't read the server's state.").await;
        session.close().await;
        let state = remote::parse_state(&text?);
        let address = target.public_address();
        let ping = if state.running { crate::core::servers::ping(&self.http()?, &address).await.ok() } else { None };
        Ok(RemoteStatus { state, address, ping })
    }

    /// start, stop, restart or backup.
    pub async fn remote_action(self: &Arc<Self>, id: &str, action: &str) -> AppResult<String> {
        if !matches!(action, "start" | "stop" | "restart" | "backup") {
            return Err(AppError::new("remote", pick("未知操作。", "Unknown action.")));
        }
        let _busy = self.claim_host(&remote::load(&self.paths, id).ok_or_else(not_set_up)?)?;
        let (target, session) = self.remote_session(id).await?;
        let output = session.run_ok(&format!("{}&& sh islet.sh {action}", remote::cd(&target.dir)), "服务器没有完成这个操作。", "The server couldn't do that.").await;
        session.close().await;
        Ok(output?.trim().to_string())
    }

    /// Types a line into the server console.
    pub async fn remote_command(&self, id: &str, text: &str) -> AppResult<()> {
        let text = text.trim().trim_start_matches('/');
        if text.is_empty() || text.len() > 1000 || text.contains(['\n', '\r']) {
            return Err(AppError::new("remote", pick("命令要写在一行里。", "Commands go on one line.")));
        }
        let (target, session) = self.remote_session(id).await?;
        let result = session.run_ok(&format!("{}&& sh islet.sh cmd {}", remote::cd(&target.dir), remote::quote(text)), "命令没有发出去。", "The command wasn't sent.").await;
        session.close().await;
        result.map(|_| ())
    }

    pub async fn remote_log(&self, id: &str, lines: u32) -> AppResult<String> {
        let (target, session) = self.remote_session(id).await?;
        let result = session.run_ok(&format!("{}&& sh islet.sh log {}", remote::cd(&target.dir), lines.clamp(10, 2000)), "读取日志失败。", "Couldn't read the log.").await;
        session.close().await;
        result
    }

    /// Copies a backup from the host to `destination`.
    pub async fn remote_download_backup(&self, id: &str, name: &str, destination: &Path) -> AppResult<()> {
        let name = remote::backup_name(name)?;
        if !destination.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.to_ascii_lowercase().ends_with(".tar.gz")) {
            return Err(AppError::new("remote", pick("请使用 .tar.gz 扩展名保存备份。", "Save the backup with a .tar.gz extension.")));
        }
        let (target, session) = self.remote_session(id).await?;
        let parent = destination.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
        let (file, partial) = tempfile::NamedTempFile::new_in(parent)?.into_parts();
        let output = session.download(&format!("{}&& cat {}", remote::cd(&target.dir), remote::quote(name)), file).await;
        session.close().await;
        let output = output?;
        if !output.ok() {
            return Err(AppError::detail("remote", pick("下载备份失败。", "Couldn't download the backup."), output.stderr));
        }
        partial.persist(destination).map_err(|err| err.error)?;
        Ok(())
    }

    fn remote_progress(&self, id: &str, stage: &str, done: u64, total: u64) {
        self.send(UiEvent::RemoteProgress { instance_id: id.to_string(), stage: stage.to_string(), done, total });
    }

    /// Builds the world's server, uploads it and starts it; an update keeps
    /// the world and the host's own settings. Runs on a blocking thread.
    ///
    /// Everything new waits beside the running server until it is complete.
    /// Then the host by itself stops the server, copies the world if the game
    /// version changes and lets the files change places, and has the old ones
    /// back if anything fails before the new server has started. Cancelling
    /// leaves the server as it was until the files move; after that it only
    /// stops the wait for the new one to come up.
    pub(super) fn deploy_server(self: &Arc<Self>, id: &str, options: DeployOptions, cancel: &CancellationToken) -> AppResult<String> {
        let runtime = tokio::runtime::Handle::current();
        let mut target = remote::load(&self.paths, id).ok_or_else(not_set_up)?;
        let instance = self.instances.get(id)?;
        let report = |zh: &'static str, en: &'static str, done: u64, total: u64| self.remote_progress(id, pick(zh, en), done, total);

        let _busy = self.claim_host(&target)?;
        report("连接服务器", "Connecting", 0, 0);
        let mut session = step(cancel, Session::connect(&target, self.remote_secret(id, &target).as_deref()))?;
        let previous = target.clone();
        let recovered = step(cancel, session.run(&remote::recover_script(&target.dir)))?;
        if recovered.stderr.contains(remote::UPLOAD_BUSY) {
            return Err(upload_busy());
        }
        if !recovered.ok() {
            return Err(AppError::detail("remote", pick("上一次更新没有完成，也没能恢复。", "The last update didn't finish, and couldn't be undone."), recovered.stderr));
        }
        let probe = remote::parse_probe(&step(cancel, session.run_ok(&remote::probe_script(&target.dir), "无法读取服务器信息。", "Couldn't look around the server."))?);
        if probe.os != "Linux" {
            return Err(AppError::detail("remote", pick("目前只支持 Linux 服务器。", "Only Linux servers are supported for now."), probe.os));
        }
        if !matches!(probe.arch.as_str(), "x86_64" | "aarch64") {
            return Err(AppError::detail("remote", pick("服务器的处理器架构不受支持。", "The server's processor isn't supported."), probe.arch));
        }
        if let Some(tool) = ["tar", "mkfifo", "setsid", "flock"].into_iter().find(|tool| !probe.has(tool)) {
            return Err(AppError::detail("remote", pick("服务器缺少必要的系统命令。", "The server lacks a command Islet needs."), tool));
        }
        let update = probe.deployed;
        if !update && !options.accept_eula {
            return Err(AppError::new("remote", pick("要先同意 Minecraft EULA，服务器才能运行。", "Agree to the Minecraft EULA first; the server won't run otherwise.")));
        }

        let build = self.paths.cache.join("remote").join(format!("{id}-{}", uuid::Uuid::new_v4().simple()));
        let archive = build.with_extension("tar.gz");
        let upload = remote::Deploy::new(&target.dir, &probe);
        let result = (|| -> AppResult<String> {
            report("生成服务端", "Building the server", 0, 0);
            let server_options = crate::core::server_pack::ServerOptions {
                accept_eula: options.accept_eula,
                memory_mb: target.memory_mb,
                world: if update { None } else { options.world.clone() },
                port: target.game_port,
                online_mode: true,
                client_pack: true,
                address: target.public_address(),
                host_uuid: None,
            };
            let (summary, pack) = self.export_server(id, &build, server_options, cancel)?;
            std::fs::write(build.join("islet.sh"), remote::script())?;
            std::fs::create_dir_all(build.join(".islet"))?;
            std::fs::write(build.join(remote::VERSION_FILE), format!("{}\n", instance.version_id))?;

            let major = self.server_java_major(&instance)?;
            if probe.java.as_ref().is_none_or(|(_, have)| *have != major) {
                report("在服务器上安装 Java", "Installing Java on the server", 0, 0);
                self.remote_java(id, &session, &upload, &probe, major, cancel)?;
            }

            report("打包", "Packing", 0, 0);
            let size = remote::pack(&build, &archive, update)?;
            if probe.free_mb.is_some_and(|free| free < size / 1024 / 1024 * 3 + 512) {
                return Err(AppError::detail("remote", pick("服务器的磁盘空间不够。", "The server is low on disk space."), format!("{} MB free", probe.free_mb.unwrap_or_default())));
            }
            report("上传", "Uploading", 0, size);
            let progress = |sent: u64| report("上传", "Uploading", sent, size);
            let output = step(cancel, session.upload(&upload.receive(size), &archive, &progress))?;
            if !output.ok() {
                return Err(AppError::detail("remote", pick("上传没有完成。", "The upload didn't finish."), output.stderr));
            }
            report("解压", "Unpacking", 0, 0);
            runtime.block_on(session.run_ok(&upload.unpack(), "上传后解压失败，服务器没有改动。", "Unpacking the upload failed; the server is unchanged."))?;
            if cancel.is_cancelled() {
                return Err(cancelled_error());
            }
            // Another game version can convert the world for good.
            let copy_world = update && probe.version.as_ref() != Some(&instance.version_id);
            let mut configure = vec![remote::configure_script(&target)];
            if update {
                // A project's settings follow it to a server that already has
                // its own server.properties.
                configure.extend(crate::core::server_pack::project_properties(&instance).into_iter().map(|(key, value)| format!("sh islet.sh set-prop {key} {}", remote::quote(&value))));
            }
            // Without an answer, or one that doesn't say how it ended, it may
            // have begun all the same.
            if let Ok(began) = runtime.block_on(session.run(&upload.begin(copy_world, &configure.join(" && "))))
                && began.status.is_some_and(|status| status != 0)
            {
                return Err(AppError::detail("remote", pick("更新没能开始，服务器没有改动。", "The update couldn't begin; the server is unchanged."), began.stderr));
            }
            let switch = self.follow_switch(id, &target, &mut session, &upload, cancel)?;
            if let Some(error) = switch_error(&switch, update) {
                return Err(error);
            }
            let schedule = format!("{}&& {}", remote::cd(&target.dir), remote::schedule_script(&target));
            let scheduled = runtime.block_on(session.run_ok(&schedule, "开机自启和每日备份没有设置成功。", "Starting at boot and the daily backup couldn't be set up."));
            if let Err(error) = &scheduled {
                tracing::warn!(%error, "couldn't schedule the server");
            }
            // On a host that has no way to do it, only turning it on is a loss.
            // After an error the host may go on with what was set before.
            let unscheduled = scheduled.map_or(true, |how| how.trim() == "none" && (target.autostart || target.daily_backup));
            let unscheduled = if unscheduled { pick("但开机自启和每日备份的设置没有生效。", " But the settings for starting at boot and the daily backup didn't take effect.") } else { "" };
            // The server that now runs needs the mods in this pack.
            let pack = pack.map(|file| self.keep_pack(id, &file)).transpose()?;

            let started = std::time::Instant::now();
            let ready = loop {
                let status = step(cancel, async {
                    tokio::time::sleep(Duration::from_secs(4)).await;
                    session.run_ok(&format!("{}&& sh islet.sh status", remote::cd(&target.dir)), "读取服务器状态失败。", "Couldn't read the server's state.").await
                });
                let state = match status {
                    Ok(text) => remote::parse_state(&text),
                    Err(_) if cancel.is_cancelled() => break false,
                    Err(error) => return Err(error),
                };
                if state.ready {
                    break true;
                }
                if !state.running {
                    let log = runtime.block_on(session.run(&format!("{}&& sh islet.sh log 30", remote::cd(&target.dir)))).map(|o| o.stdout).unwrap_or_default();
                    let mut message = pick("服务器启动后又退出了，看看详情里的日志。", "The server stopped right after starting; see the log in the details.").to_string();
                    if let Some(backup) = &switch.backup {
                        message += &crate::tr!("更新前的存档备份在服务器的 {}。", " The world from before the update is in {} on the server.", backup);
                    }
                    return Err(AppError::detail("remote", message, log));
                }
                let waited = started.elapsed().as_secs();
                report("等待服务器启动", "Waiting for the server", waited, 0);
                if waited > 20 * 60 {
                    return Err(AppError::new("remote", pick("服务器 20 分钟还没启动完，请在云服务器管理里看看日志。", "The server hasn't finished starting after 20 minutes; check its log.")));
                }
            };

            let address = target.public_address();
            let mut reachable = false;
            if ready {
                report("检查好友能否连上", "Checking friends can reach it", 0, 0);
                reachable = runtime.block_on(crate::core::servers::ping(&self.http()?, &address)).is_ok();
            }
            target.deployed_at = Some(crate::core::util::now_millis());
            self.save_remote_target(id, Some(&previous), &target)?;
            if !ready {
                return Ok(pick("新的服务端已经上传，服务器正在启动；没有等它启动完，稍后可以在云服务器管理里查看状态。", "The new server is uploaded and starting. Islet didn't wait for it; check its state in the server manager in a moment.").to_string() + unscheduled);
            }

            let what = if crate::core::instances::runs_plugins(&instance.loader) { crate::core::i18n::pick("插件", "plugins") } else { crate::core::i18n::pick("模组", "mods") };
            let mut message = if update {
                crate::tr!("服务器已更新并重新启动，带 {} 个{what}。", "The server is updated and running again with {} {what}.", summary.mods)
            } else {
                crate::tr!("服务器已经在 {address} 运行，带 {} 个{what}。", "The server is running at {address} with {} {what}.", summary.mods)
            };
            if let Some(pack) = &pack {
                message += &crate::tr!("把「{}」发给好友，导入后就能进服。", " Send \"{}\" to friends; once imported they can join.", pack.file_name().unwrap_or_default().to_string_lossy());
            }
            message += unscheduled;
            if !reachable {
                message += &crate::tr!(
                    "但从本机无法连通 {address}：请在云服务器防火墙中放行 TCP {} 端口。",
                    " But {address} can't be reached from here: allow TCP port {} in the cloud firewall.",
                    target.game_port
                );
            }
            Ok(message)
        })();
        // Best effort: a later upload clears what stays behind.
        let _ = runtime.block_on(tokio::time::timeout(Duration::from_secs(60), session.run(&upload.discard())));
        runtime.block_on(session.close());
        let _ = std::fs::remove_dir_all(&build);
        let _ = std::fs::remove_file(&archive);
        result
    }

    /// Follows the switch, which the host makes by itself, to its end. A lost
    /// connection is made anew.
    fn follow_switch(&self, id: &str, target: &Target, session: &mut Session, upload: &remote::Deploy, cancel: &CancellationToken) -> AppResult<Switch> {
        let runtime = tokio::runtime::Handle::current();
        let look = |session: &Session| {
            runtime.block_on(async {
                let script = upload.look(cancel.is_cancelled());
                let seen = session.run_ok(&script, "读取更新的进度失败。", "Couldn't read how far the update is.");
                tokio::time::timeout(Duration::from_secs(30), seen).await.ok()?.ok()
            })
        };
        let mut heard = std::time::Instant::now();
        let mut stage = String::new();
        let mut copied = 0;
        let mut moved_on = std::time::Instant::now();
        let mut cancelled = false;
        // What came of finishing a switch that the host had ended.
        let mut recovered: Option<Result<(), String>> = None;
        loop {
            std::thread::sleep(Duration::from_secs(1));
            let Some(text) = look(session) else {
                if heard.elapsed() > Duration::from_secs(120) {
                    return Err(AppError::new(
                        "remote",
                        pick("和服务器的连接断了，还不知道更新的结果。服务器会自己做完更新，不成功就恢复原来的服务器。连上后再更新一次。", "The connection to the server was lost, so the result isn't known yet. The server finishes the update by itself, or has the old server back. Update again once it can be reached."),
                    ));
                }
                let secret = self.remote_secret(id, target);
                let again = Session::connect(target, secret.as_deref());
                if let Ok(Ok(fresh)) = runtime.block_on(tokio::time::timeout(Duration::from_secs(30), again)) {
                    *session = fresh;
                }
                continue;
            };
            heard = std::time::Instant::now();
            let switch = remote::parse_switch(&text);
            match switch.ended {
                None => {}
                // The host ended it, as when it ran out of memory. Finishing it
                // leaves an end to be seen in the next round, unless it had not
                // touched anything.
                Some(Ended::Gone) => match recovered.take() {
                    Some(Ok(())) if switch.stage.is_empty() => return Ok(Switch { ended: Some(Ended::Failed), ..switch }),
                    Some(Ok(())) => return Err(unknown_end()),
                    Some(Err(detail)) => return Ok(Switch { ended: Some(Ended::Stuck), detail, ..switch }),
                    None => {
                        let script = remote::recover_script(&target.dir);
                        let recover = session.run(&script);
                        recovered = match runtime.block_on(async { tokio::time::timeout(Duration::from_secs(300), recover).await }) {
                            Ok(Ok(output)) if output.ok() => Some(Ok(())),
                            // Another launcher is at it already.
                            Ok(Ok(output)) if output.stderr.contains(remote::UPLOAD_BUSY) => None,
                            Ok(Ok(output)) if output.status.is_some() => Some(Err(output.stderr)),
                            // The connection was lost, or it takes long. What
                            // became of it is seen in the next rounds.
                            _ => None,
                        };
                    }
                },
                Some(_) => return Ok(switch),
            }
            // A disk that hangs must not keep the player here for good.
            if switch.stage != stage || switch.copied != copied || cancel.is_cancelled() != cancelled {
                (copied, cancelled) = (switch.copied, cancel.is_cancelled());
                moved_on = std::time::Instant::now();
            } else if moved_on.elapsed() > Duration::from_secs(if cancelled { 5 * 60 } else { 20 * 60 }) {
                return Err(unknown_end());
            }
            if switch.stage != stage {
                stage = switch.stage;
                let doing = match stage.as_str() {
                    "stop" => Some(pick("停止服务器", "Stopping the server")),
                    "backup" => Some(pick("备份存档", "Backing up the world")),
                    "replace" => Some(pick("替换文件", "Replacing the files")),
                    "start" => Some(pick("启动服务器", "Starting the server")),
                    "restore" => Some(pick("恢复原来的服务器", "Putting the old server back")),
                    _ => None,
                };
                if let Some(doing) = doing {
                    self.remote_progress(id, doing, 0, 0);
                }
            }
        }
    }

    /// Gets the Java the game needs to the host, beside the server until the
    /// files change places: fetched by the host itself when it can, else
    /// downloaded here and uploaded.
    fn remote_java(&self, id: &str, session: &Session, upload: &remote::Deploy, probe: &Probe, major: u32, cancel: &CancellationToken) -> AppResult<()> {
        let runtime = tokio::runtime::Handle::current();
        let source = self.settings.get().download_source;
        let http = self.http()?;
        let java = runtime.block_on(crate::core::java::runtime::linux_runtime(&http, major, &probe.arch, source, cancel))?;
        if (probe.has("curl") || probe.has("wget")) && probe.has("sha256sum") {
            match step(cancel, session.run(&upload.fetch_java(&java.sha256, &java.urls))) {
                Ok(output) if output.ok() => return Ok(()),
                Err(error) if error.code() == "cancelled" => return Err(error),
                _ => {}
            }
            tracing::warn!("the host couldn't fetch Java itself; uploading it");
        }
        let archive = runtime.block_on(crate::core::java::runtime::download_linux_runtime(&http, &self.paths, &java, cancel))?;
        let size = std::fs::metadata(&archive)?.len();
        let progress = |sent: u64| self.remote_progress(id, pick("上传 Java", "Uploading Java"), sent, size);
        let output = step(cancel, session.upload(&upload.receive_java(), &archive, &progress))?;
        if !output.ok() {
            return Err(AppError::detail("remote", pick("在服务器上安装 Java 失败。", "Couldn't install Java on the server."), output.stderr));
        }
        Ok(())
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn editing_a_saved_host_does_not_offer_its_password_or_replace_its_pin() {
        let (_root, services, id) = super::super::tests::crash_services();
        let target = Target { host: "original.example".into(), dir: "world".into(), fingerprint: Some("pinned".into()), ..Default::default() };
        remote::save(&services.paths, &id, &target).unwrap();
        let key = secret_key(&id, &target).unwrap();
        lock(&services.remote_secrets).insert(key, "test fixture".into());
        let changed = Target { host: "new.example".into(), fingerprint: target.fingerprint.clone(), ..target.clone() };
        let error = services.remote_connect(&id, changed, None, |_| std::future::ready(false)).await.unwrap_err();
        assert_eq!(error.code(), "remote_password");
        assert_eq!(remote::load(&services.paths, &id).unwrap(), target);
    }

    #[test]
    fn saved_credentials_require_the_same_verified_login() {
        let target = Target { host: "server.example".into(), fingerprint: Some("pinned-key".into()), ..Default::default() };
        let key = secret_key("world", &target).unwrap();
        let edits = [
            Target { host: "other.example".into(), ..target.clone() },
            Target { port: 2022, ..target.clone() },
            Target { user: "player".into(), ..target.clone() },
            Target { auth: "key".into(), ..target.clone() },
            Target { key_path: Some("other-key".into()), ..target.clone() },
            Target { fingerprint: Some("other-pin".into()), ..target.clone() },
        ];
        for other in edits {
            assert_ne!(secret_key("world", &other).unwrap(), key);
        }
        assert_ne!(secret_key("other-world", &target).unwrap(), key);
        assert!(secret_key("world", &Target { fingerprint: None, ..target }).is_none());
    }
}
