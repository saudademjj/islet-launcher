//! A server on a Linux computer of the player's own, usually a rented cloud
//! host, reached over SSH. Islet uploads the server it builds there, keeps
//! it running with a small control script (`islet.sh`), backs the world up
//! and brings mod changes over. Nothing on the host needs root, and nothing
//! goes through anyone else's servers.
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use russh::keys::{HashAlg, PrivateKeyWithHashAlg, PublicKeyOrCertificate};
use russh::{ChannelMsg, client};
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use crate::core::error::{AppError, AppResult};
use crate::core::i18n::pick;
use crate::core::paths::AppPaths;

/// The control script, uploaded beside the server.
pub const SCRIPT: &str = include_str!("remote/islet.sh");

/// What puts an uploaded server in place, see `Deploy`.
const DEPLOY: &str = include_str!("remote/deploy.sh");

/// Normalizes a Unix shell script so it always uses LF (`\n`) line endings.
fn normalize_unix_script(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

/// The control script with Unix (`\n`) line endings, even if built from a
/// Windows checkout that converted `islet.sh` to CRLF.
pub fn script() -> String {
    normalize_unix_script(SCRIPT)
}

/// Where a world's server lives and how it is kept.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Target {
    pub host: String,
    pub port: u16,
    pub user: String,
    /// "password" or "key".
    pub auth: String,
    pub key_path: Option<String>,
    /// The server's folder, under the user's home unless absolute.
    pub dir: String,
    pub game_port: u16,
    /// Where friends join; the host and game port when empty.
    pub address: String,
    /// The host key seen on the first connection ("SHA256:…"). A different
    /// key later stops every connection.
    pub fingerprint: Option<String>,
    /// Start the server when the host boots.
    pub autostart: bool,
    pub daily_backup: bool,
    pub keep_backups: u32,
    pub memory_mb: u32,
    pub online_mode: bool,
    /// When the server was last uploaded, in milliseconds.
    pub deployed_at: Option<i64>,
}

impl Default for Target {
    fn default() -> Self {
        Self {
            host: String::new(),
            port: 22,
            user: "root".into(),
            auth: "password".into(),
            key_path: None,
            dir: String::new(),
            game_port: 25565,
            address: String::new(),
            fingerprint: None,
            autostart: true,
            daily_backup: true,
            keep_backups: 7,
            memory_mb: 4096,
            online_mode: true,
            deployed_at: None,
        }
    }
}

impl Target {
    pub fn public_address(&self) -> String {
        if !self.address.trim().is_empty() {
            return self.address.trim().to_string();
        }
        let host = if self.host.contains(':') { format!("[{}]", self.host) } else { self.host.clone() };
        if self.game_port == 25565 { host } else { format!("{host}:{}", self.game_port) }
    }

    /// The fields a person typed, checked before anything connects.
    pub fn validate(&self) -> AppResult<()> {
        let bad = |zh: &'static str, en: &'static str| Err(AppError::new("remote_target", pick(zh, en)));
        if self.host.trim().is_empty() || self.host.chars().any(|c| c.is_whitespace() || c.is_control() || c == '/' || c == '@') {
            return bad("请填写服务器的 IP 或域名。", "Enter the server's IP address or domain.");
        }
        if self.user.trim().is_empty() || !self.user.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c)) {
            return bad("用户名只能有字母、数字和 . _ -。", "The user name may only have letters, digits and . _ -.");
        }
        if self.port == 0 || self.game_port == 0 {
            return bad("端口要在 1 到 65535 之间。", "Ports go from 1 to 65535.");
        }
        safe_dir(&self.dir)?;
        if !matches!(self.auth.as_str(), "key" | "password") {
            return bad("未知的 SSH 登录方式。", "Unknown SSH authentication method.");
        }
        if self.auth == "key" && self.key_path.as_deref().is_none_or(|p| p.trim().is_empty()) {
            return bad("请选择私钥文件。", "Choose the private key file.");
        }
        if self.memory_mb != 0 && !(512..=65536).contains(&self.memory_mb) {
            return bad("内存要在 512 到 65536 MB 之间，或者选自动。", "Memory goes from 512 to 65536 MB, or automatic.");
        }
        Ok(())
    }
}

/// Folders the control script can live in: no spaces, quotes or `..`, so
/// they can stand unquoted in cron and systemd lines.
fn safe_dir(dir: &str) -> AppResult<()> {
    let ok = !dir.is_empty()
        && dir.len() <= 200
        && dir.chars().all(|c| c.is_ascii_alphanumeric() || "._-/".contains(c))
        && !dir.split('/').any(|part| part == "..")
        && !dir.trim_end_matches('/').is_empty()
        && !dir.starts_with('-');
    if ok {
        Ok(())
    } else {
        Err(AppError::new("remote_target", pick("服务器目录只能用字母、数字和 . _ - /，例如 islet/survival。", "The server folder may only use letters, digits and . _ - /, e.g. islet/survival.")))
    }
}

/// A folder name for a world on the host, from its name when that is ASCII.
pub fn default_dir(name: &str, id: &str) -> String {
    let slug: String = name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' })
        .collect::<String>()
        .split('-')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    let slug = if slug.len() >= 3 { slug.chars().take(32).collect() } else { format!("world-{}", id.chars().filter(char::is_ascii_alphanumeric).take(8).collect::<String>()) };
    format!("islet/{slug}")
}

fn target_file(paths: &AppPaths, id: &str) -> AppResult<PathBuf> {
    AppPaths::validate_instance_id(id)?;
    Ok(paths.instance_dir(id).join("remote.json"))
}

pub fn load(paths: &AppPaths, id: &str) -> Option<Target> {
    serde_json::from_slice(&std::fs::read(target_file(paths, id).ok()?).ok()?).ok()
}

pub fn save(paths: &AppPaths, id: &str, target: &Target) -> AppResult<()> {
    crate::core::util::atomic_write(&target_file(paths, id)?, &serde_json::to_vec_pretty(target)?)
}

pub fn forget(paths: &AppPaths, id: &str) -> AppResult<()> {
    match std::fs::remove_file(target_file(paths, id)?) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.into()),
        _ => Ok(()),
    }
}

/// `'text'` for a POSIX shell (and bash, zsh and fish, which read it alike).
pub fn quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

fn ssh_error(zh: &'static str, en: &'static str, detail: impl ToString) -> AppError {
    AppError::detail("remote", pick(zh, en), detail.to_string())
}

/// Checks the host key: any key the first time (it is then remembered),
/// only that key afterwards.
struct Handler {
    expected: Option<String>,
    seen: Arc<Mutex<Option<String>>>,
}

impl client::Handler for Handler {
    type Error = russh::Error;

    async fn check_server_key(&mut self, key: &PublicKeyOrCertificate) -> Result<bool, Self::Error> {
        let fingerprint = match key {
            PublicKeyOrCertificate::PublicKey { key, .. } => key.fingerprint(HashAlg::Sha256).to_string(),
            PublicKeyOrCertificate::Certificate(certificate) => certificate.public_key().fingerprint(HashAlg::Sha256).to_string(),
        };
        let trusted = self.expected.as_ref().is_none_or(|expected| *expected == fingerprint);
        *self.seen.lock().unwrap_or_else(|e| e.into_inner()) = Some(fingerprint);
        Ok(trusted)
    }
}

/// What a command printed and how it ended.
#[derive(Debug, Default)]
pub struct Output {
    pub status: Option<u32>,
    pub stdout: String,
    pub stderr: String,
}

impl Output {
    pub fn ok(&self) -> bool {
        self.status == Some(0)
    }
}

/// One SSH connection; every command runs in a channel of its own.
pub struct Session {
    handle: client::Handle<Handler>,
    /// The host key, for the target to remember.
    pub fingerprint: String,
}

/// What to feed a command, and what to tell about the bytes sent so far.
type Input<'a> = (&'a mut (dyn tokio::io::AsyncRead + Unpin + Send), &'a (dyn Fn(u64) + Sync));

impl Session {
    pub async fn connect(target: &Target, secret: Option<&str>) -> AppResult<Self> {
        if target.auth == "password" && secret.is_none_or(str::is_empty) {
            return Err(AppError::new("remote_password", pick(
                "请在服务器设置中选择「修改连接」并重新输入 SSH 密码。",
                "Choose Change connection in server settings and enter the SSH password again.",
            )));
        }
        if target.fingerprint.as_deref().is_none_or(str::is_empty) {
            return Err(AppError::new("remote_trust", pick("请先连接并核对服务器指纹。", "Connect and verify the server fingerprint first.")));
        }
        Self::connect_confirmed(target, secret, false, |_| std::future::ready(false)).await
    }

    /// First-use approval happens on this SSH transport, before any authentication.
    pub(crate) async fn connect_confirmed<F: Future<Output = bool>>(
        target: &Target, secret: Option<&str>, changed_login: bool, confirm: impl FnOnce(String) -> F,
    ) -> AppResult<Self> {
        target.validate()?;
        let config = Arc::new(client::Config {
            inactivity_timeout: Some(Duration::from_secs(120)),
            keepalive_interval: Some(Duration::from_secs(20)),
            nodelay: true,
            ..Default::default()
        });
        let seen = Arc::new(Mutex::new(None));
        let handler = Handler { expected: target.fingerprint.clone(), seen: seen.clone() };
        let address = (target.host.trim().trim_start_matches('[').trim_end_matches(']').to_string(), target.port);
        let connected = tokio::time::timeout(Duration::from_secs(20), client::connect(config, address, handler)).await;
        let seen = seen.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let mut handle = match connected {
            Err(_) => return Err(ssh_error("连不上服务器的 SSH 端口，请检查地址、端口和服务器防火墙。", "Couldn't reach the server's SSH port; check the address, port, and firewall.", "timed out")),
            Ok(Ok(handle)) => handle,
            Ok(Err(error)) => {
                if let (Some(expected), Some(seen)) = (&target.fingerprint, &seen)
                    && expected != seen
                {
                    return Err(ssh_error(
                        "服务器身份指纹已变更，为保护安全已中止连接。若刚重装过系统，请先在「设置 → 忘记这台服务器」后重新连接。",
                        "The server's host key changed, so Islet stopped for safety. If you reinstalled the OS, use Settings → Forget this server and reconnect.",
                        format!("expected {expected}, got {seen}"),
                    ));
                }
                return Err(ssh_error("连不上服务器的 SSH，检查地址和端口。", "Couldn't connect over SSH; check the address and port.", error));
            }
        };
        let fingerprint = seen.filter(|s| !s.is_empty()).ok_or_else(|| AppError::new("remote_trust", pick("未收到服务器指纹。", "No server fingerprint was received.")))?;
        if (target.fingerprint.is_none() || changed_login) && !confirm(fingerprint.clone()).await {
            return Err(AppError::new("remote_trust", pick("已取消对这台 SSH 服务器的信任。", "SSH server trust was declined.")));
        }
        let user = target.user.trim().to_string();
        let accepted = if target.auth == "key" {
            let path = target.key_path.clone().unwrap_or_default();
            let key = russh::keys::load_secret_key(&path, secret.filter(|s| !s.is_empty())).map_err(|error| {
                ssh_error("读不了私钥文件；如果它有口令，请填在密码框里。", "Couldn't read the private key; if it has a passphrase, enter it in the password field.", error)
            })?;
            let hash = handle.best_supported_rsa_hash().await.map_err(|e| ssh_error("SSH 握手失败。", "The SSH handshake failed.", e))?.flatten();
            handle.authenticate_publickey(user, PrivateKeyWithHashAlg::new(Arc::new(key), hash)).await
        } else {
            handle.authenticate_password(user, secret.unwrap_or_default()).await
        }
        .map_err(|error| ssh_error("SSH 登录失败。", "SSH sign-in failed.", error))?;
        if !accepted.success() {
            return Err(ssh_error("用户名、密码或密钥不对，服务器拒绝了登录。", "The server refused the user name, password or key.", format!("{accepted:?}")));
        }
        Ok(Self { handle, fingerprint })
    }

    /// Runs `script` with `sh` in the user's home, feeding it `input`.
    async fn exec(&self, script: &str, input: Option<Input<'_>>, mut sink: Option<&mut tokio::fs::File>) -> AppResult<Output> {
        let channel = self.handle.channel_open_session().await.map_err(|e| ssh_error("SSH 连接断开了。", "The SSH connection dropped.", e))?;
        channel.exec(true, format!("sh -c {}", quote(script))).await.map_err(|e| ssh_error("无法在服务器上运行命令。", "Couldn't run a command on the server.", e))?;
        let (mut rx, tx) = channel.split();
        let mut output = Output::default();
        let (mut stdout, mut stderr) = (Vec::new(), Vec::new());

        let recv = async {
            while let Some(message) = rx.wait().await {
                match message {
                    ChannelMsg::Data { data } => match sink.as_mut() {
                        Some(file) => file.write_all(&data).await?,
                        None => stdout.extend_from_slice(&data),
                    },
                    ChannelMsg::ExtendedData { data, .. } => stderr.extend_from_slice(&data),
                    ChannelMsg::ExitStatus { exit_status } => output.status = Some(exit_status),
                    _ => {}
                }
            }
            Ok::<(), AppError>(())
        };

        if let Some((reader, progress)) = input {
            // Drain incoming channel messages concurrently with uploads: on a
            // fast loopback link, unread window/output messages can fill
            // russh's bounded per-channel queue and stall the session loop,
            // while an early remote close with a zero send window would park
            // `data_bytes` forever unless the send future is dropped when `rx`
            // ends.
            let mut sent = 0u64;
            let mut in_flight = false;
            let mut eof_reached = false;
            enum Outcome {
                SendDone(AppResult<()>),
                RecvDone(AppResult<()>),
            }
            let outcome = {
                let send = async {
                    let mut buffer = vec![0u8; 256 * 1024];
                    // A few reports a second are enough for a progress bar.
                    let mut reported = std::time::Instant::now();
                    loop {
                        let read = match reader.read(&mut buffer).await {
                            Ok(0) => {
                                eof_reached = true;
                                progress(sent);
                                break;
                            }
                            Ok(n) => n,
                            Err(err) => {
                                let _ = tx.close().await;
                                return Err(AppError::from(err));
                            }
                        };
                        in_flight = true;
                        tx.data_bytes(buffer[..read].to_vec())
                            .await
                            .map_err(|e| ssh_error("上传中断了。", "The upload was interrupted.", e))?;
                        in_flight = false;
                        sent += read as u64;
                        if reported.elapsed() >= Duration::from_millis(250) {
                            reported = std::time::Instant::now();
                            progress(sent);
                        }
                    }
                    tx.eof()
                        .await
                        .map_err(|e| ssh_error("上传中断了。", "The upload was interrupted.", e))
                };
                tokio::pin!(send);
                tokio::pin!(recv);
                tokio::select! {
                    res = &mut send => {
                        if matches!(&res, Err(AppError::Io(_))) {
                            Outcome::SendDone(res)
                        } else {
                            if res.is_err() {
                                let _ = tx.close().await;
                            }
                            recv.await?;
                            Outcome::SendDone(res)
                        }
                    }
                    res = &mut recv => Outcome::RecvDone(res),
                }
            };
            match outcome {
                Outcome::SendDone(Ok(())) => {}
                Outcome::SendDone(Err(err)) => {
                    if matches!(err, AppError::Io(_)) {
                        return Err(err);
                    }
                    let finished_cleanly = eof_reached && output.ok();
                    let remote_failed = output.status.is_some_and(|s| s != 0);
                    if !finished_cleanly && !remote_failed {
                        return Err(err);
                    }
                }
                Outcome::RecvDone(Err(err)) => {
                    let _ = tx.close().await;
                    return Err(err);
                }
                Outcome::RecvDone(Ok(())) => {
                    // Remote closed the channel before `send` returned (e.g.
                    // `tar -xzf -` exited 0 right after the final chunk, or
                    // failed partway through). Check if all bytes were sent.
                    let all_sent = eof_reached || (!in_flight && reader.read(&mut [0u8; 1]).await? == 0);
                    if all_sent {
                        if !eof_reached {
                            progress(sent);
                        }
                    } else if output.status.is_none_or(|s| s == 0) {
                        return Err(ssh_error(
                            "上传中断了。",
                            "The upload was interrupted.",
                            "remote closed channel before upload finished",
                        ));
                    }
                }
            }
        } else {
            recv.await?;
        }
        output.stdout = String::from_utf8_lossy(&stdout).into_owned();
        output.stderr = String::from_utf8_lossy(&stderr).into_owned();
        Ok(output)
    }

    pub async fn run(&self, script: &str) -> AppResult<Output> {
        self.exec(script, None, None).await
    }

    /// Runs `script`, failing with its error output unless it succeeds.
    pub async fn run_ok(&self, script: &str, zh: &'static str, en: &'static str) -> AppResult<String> {
        let output = self.run(script).await?;
        if !output.ok() {
            let detail = if output.stderr.trim().is_empty() { &output.stdout } else { &output.stderr };
            return Err(ssh_error(zh, en, tail(detail, 12)));
        }
        Ok(output.stdout)
    }

    /// Streams a local file into `script`'s input.
    pub async fn upload(&self, script: &str, file: &Path, progress: &(dyn Fn(u64) + Sync)) -> AppResult<Output> {
        let mut reader = tokio::fs::File::open(file).await?;
        self.exec(script, Some((&mut reader, progress)), None).await
    }

    /// Writes what `script` prints to a local file.
    pub async fn download(&self, script: &str, file: std::fs::File) -> AppResult<Output> {
        let mut writer = tokio::fs::File::from_std(file);
        let output = self.exec(script, None, Some(&mut writer)).await?;
        writer.flush().await?;
        Ok(output)
    }

    pub async fn close(self) {
        let _ = self.handle.disconnect(russh::Disconnect::ByApplication, "", "en").await;
    }
}

fn tail(text: &str, lines: usize) -> String {
    let all: Vec<&str> = text.lines().collect();
    all[all.len().saturating_sub(lines)..].join("\n")
}

/// `cd` into the server folder, from the home folder.
pub fn cd(dir: &str) -> String {
    format!("cd \"$HOME\" && cd {} ", quote(dir))
}

/// What the host is and has, from one round trip.
#[derive(Debug, Default, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Probe {
    pub os: String,
    pub arch: String,
    pub root: bool,
    pub tools: Vec<String>,
    /// Java's major version: the one in the server folder, else the system's.
    pub java: Option<(String, u32)>,
    /// The control script is already there.
    pub deployed: bool,
    /// The game version of the server there, when it was uploaded by a
    /// launcher that notes it.
    pub version: Option<String>,
    /// Which server is there, for `Deploy::new`.
    pub seen: String,
    pub free_mb: Option<u64>,
}

impl Probe {
    pub fn has(&self, tool: &str) -> bool {
        self.tools.iter().any(|t| t == tool)
    }
}

pub fn probe_script(dir: &str) -> String {
    format!(
        r#"cd "$HOME"; D={dir}
echo "os=$(uname -s)"; echo "arch=$(uname -m)"; echo "uid=$(id -u)"
for c in tar curl wget sha256sum setsid flock mkfifo crontab systemctl; do command -v $c >/dev/null 2>&1 && echo "has=$c"; done
for j in "$D/java/bin/java" java; do v=$("$j" -version 2>&1 | head -n 1) && echo "java=$j|$v"; done
[ -f "$D/islet.sh" ] && s=1 || s=0
echo "seen=$s $({{ cd "$D" 2>/dev/null && cat .islet/last {VERSION_FILE} islet.sh start.sh 2>/dev/null; }} | cksum) $(head -n 1 "$D/{VERSION_FILE}" 2>/dev/null)"
p="$D"; while [ ! -d "$p" ]; do p=$(dirname "$p"); done; echo "free=$(df -Pk "$p" | awk 'NR==2 {{print $4}}')"
true"#,
        dir = quote(dir)
    )
}

/// Java's major version from the first line of `java -version`.
pub fn java_major(line: &str) -> Option<u32> {
    let version = line.split('"').nth(1)?;
    let mut parts = version.split(['.', '_', '-', '+']);
    let first: u32 = parts.next()?.parse().ok()?;
    if first == 1 { parts.next()?.parse().ok() } else { Some(first) }
}

pub fn parse_probe(text: &str) -> Probe {
    let mut probe = Probe::default();
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else { continue };
        match key {
            "os" => probe.os = value.trim().to_string(),
            "arch" => probe.arch = crate::core::platform::normalize_arch(value.trim()).to_string(),
            "uid" => probe.root = value.trim() == "0",
            "has" => probe.tools.push(value.trim().to_string()),
            "java" if probe.java.is_none() => {
                if let Some((path, version)) = value.split_once('|') {
                    probe.java = java_major(version).map(|major| (path.to_string(), major));
                }
            }
            // All from one line, which the switch compares: nothing in it can
            // be of another moment than the rest without being noticed.
            "seen" => {
                let mut parts = value.splitn(4, ' ');
                probe.deployed = parts.next() == Some("1");
                probe.version = parts.nth(2).map(str::trim).filter(|version| !version.is_empty()).map(str::to_string);
                probe.seen = value.to_string();
            }
            "free" => probe.free_mb = value.trim().parse::<u64>().ok().map(|kb| kb / 1024),
            _ => {}
        }
    }
    probe
}

/// The server's state, as `islet.sh status` reports it.
#[derive(Debug, Default, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct State {
    pub running: bool,
    /// The log says the server finished starting.
    pub ready: bool,
    /// Backups on the host, newest first: (file, bytes).
    pub backups: Vec<(String, u64)>,
    pub scheduled: String,
}

pub fn parse_state(text: &str) -> State {
    let mut state = State::default();
    for line in text.lines() {
        match line.split_once('=') {
            Some(("state", value)) => state.running = value.trim() == "running",
            Some(("ready", value)) => state.ready = value.trim() == "1",
            Some(("backup", value)) => {
                if let Some((size, name)) = value.trim().split_once(' ') {
                    state.backups.push((name.to_string(), size.parse().unwrap_or(0)));
                }
            }
            Some(("schedule", value)) => state.scheduled = value.trim().to_string(),
            _ => {}
        }
    }
    state
}

/// The server folder as a gzipped tar, without the files that must survive
/// an update on the host when `update` is set, and without packs for
/// friends.
pub fn pack(source: &Path, archive: &Path, update: bool) -> AppResult<u64> {
    let keep_remote = ["world", "server.properties", "ops.json", "whitelist.json", "banned-players.json", "banned-ips.json", "usercache.json"];
    let file = std::fs::File::create(archive)?;
    let mut tar = tar::Builder::new(flate2::write::GzEncoder::new(file, flate2::Compression::fast()));
    tar.follow_symlinks(false);
    for entry in std::fs::read_dir(source)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.ends_with(".mrpack") || (update && keep_remote.contains(&name.as_str())) {
            continue;
        }
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            tar.append_dir_all(&name, &path)?;
        } else {
            tar.append_path_with_name(&path, &name)?;
        }
    }
    tar.into_inner()?.finish()?.sync_all()?;
    Ok(std::fs::metadata(archive)?.len())
}

/// The game version of an uploaded server, in its folder.
pub const VERSION_FILE: &str = ".islet/version";

/// Finishes an upload that was cut off while its files changed places, as
/// when the host lost power: that one's own script knows how. Fails while
/// another one is at it, which says `UPLOAD_BUSY`.
pub fn recover_script(dir: &str) -> String {
    let lines = format!(
        r#"[ -d {dir} ] || exit 0
cd {dir} || exit 1
[ -f .islet/switching ] || exit 0
task=$(cat .islet/switching)
case "$task" in ''|*[!0-9a-f]*) echo "nothing says which upload was interrupted" >&2; exit 1 ;; esac
sh ".islet/deploy-$task/worker" recover"#,
        dir = quote(dir)
    );
    format!("cd \"$HOME\" && sh -c {}", quote(&lines))
}

pub const UPLOAD_BUSY: &str = "another upload is being put in place";

/// How a switch ended, see `deploy.sh`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Ended {
    /// The new server has started.
    Ok,
    /// Everything is as before.
    Failed,
    /// The same, because the player asked for it.
    Cancelled,
    /// The old server couldn't be put back.
    Stuck,
    /// It was cut off; `recover_script` finishes it.
    Gone,
}

/// How far a switch is.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Switch {
    pub stage: String,
    /// The copy of the world it made.
    pub backup: Option<String>,
    /// How much of that is there yet, in KB.
    pub copied: u64,
    pub ended: Option<Ended>,
    /// The stage that led to the end, and what it said.
    pub at: String,
    pub detail: String,
}

pub fn parse_switch(text: &str) -> Switch {
    let mut switch = Switch::default();
    let mut lines = text.lines();
    for line in lines.by_ref() {
        match line.split_once('=') {
            Some(("stage", value)) => switch.stage = value.to_string(),
            Some(("backup", value)) => switch.backup = backup_name(value).ok().map(str::to_string),
            Some(("copied", value)) => switch.copied = value.trim().parse().unwrap_or(0),
            Some(("ended", value)) => {
                switch.ended = match value {
                    "ok" => Some(Ended::Ok),
                    "failed" => Some(Ended::Failed),
                    "cancelled" => Some(Ended::Cancelled),
                    "gone" => Some(Ended::Gone),
                    _ => Some(Ended::Stuck),
                }
            }
            Some(("at", value)) => {
                switch.at = value.to_string();
                break;
            }
            _ => {}
        }
    }
    switch.detail = lines.collect::<Vec<_>>().join("\n");
    switch
}

/// One upload of a server to its folder on the host: the shell lines for
/// each step, all in `deploy.sh`. The server that runs there is left alone
/// up to `begin`, so everything before that can end at any point; from there
/// on the host does the rest by itself.
pub struct Deploy {
    dir: String,
    /// Names the folder this upload works in, so two never share one.
    task: String,
    update: bool,
    seen: String,
}

impl Deploy {
    /// For the folder as `probe` found it: an update when a server is there
    /// already. The switch is refused if that has changed by then.
    pub fn new(dir: &str, probe: &Probe) -> Self {
        Self { dir: dir.to_string(), task: uuid::Uuid::new_v4().simple().to_string(), update: probe.deployed, seen: probe.seen.clone() }
    }

    fn script(&self, backup: bool, call: &str) -> String {
        format!("TASK={} UPDATE={} BACKUP={} SEEN={}\n{}\n{call}\n", self.task, u8::from(self.update), u8::from(backup), quote(&self.seen), normalize_unix_script(DEPLOY))
    }

    /// In a shell of its own: the login shell may not be a POSIX one.
    fn lines(&self, enter: &str, call: &str) -> String {
        format!("cd \"$HOME\" && sh -c {}", quote(&format!("{enter}\n{}", self.script(false, call))))
    }

    fn step(&self, call: &str) -> String {
        self.lines(&format!("mkdir -p {d} && cd {d} || exit 1", d = quote(&self.dir)), call)
    }

    /// A step that has nothing to do when the folder isn't there.
    fn if_there(&self, call: &str) -> String {
        self.lines(&format!("[ -d {d} ] || exit 0\ncd {d} || exit 1", d = quote(&self.dir)), call)
    }

    /// Fetches the Java with this SHA-256 from the first address that has it.
    pub fn fetch_java(&self, sha256: &str, urls: &[String]) -> String {
        let urls: Vec<String> = urls.iter().map(|url| quote(url)).collect();
        self.step(&format!("fetch_java {} {}", quote(sha256), urls.join(" ")))
    }

    /// Takes a Java archive as its input.
    pub fn receive_java(&self) -> String {
        self.step("receive_java")
    }

    /// Takes the server's archive, `size` bytes, as its input.
    pub fn receive(&self, size: u64) -> String {
        self.step(&format!("receive {size}"))
    }

    pub fn unpack(&self) -> String {
        self.step("unpack")
    }

    /// Lets the host stop the server, copy its world if `backup` is set (a
    /// new game version converts it for good), move the new files in, run
    /// `configure` in the server's folder and start the new server; or have
    /// the old one back if any of that fails.
    pub fn begin(&self, backup: bool, configure: &str) -> String {
        let worker = format!("cd \"$(dirname \"$0\")/../..\" || exit 1\n{}", self.script(backup, "\"$@\""));
        self.step(&format!(
            "printf %s {} > \"$W/configure\" && printf %s {} > \"$W/worker\" && begin",
            quote(&format!("{configure}\n")),
            quote(&worker)
        ))
    }

    /// How far that is, for `parse_switch`. With `cancel` it is asked to
    /// leave the old server, which is heeded until the files change places.
    pub fn look(&self, cancel: bool) -> String {
        self.step(if cancel { "cancel\nlook" } else { "look" })
    }

    /// Clears away what this upload left.
    pub fn discard(&self) -> String {
        self.if_there("discard")
    }
}

/// Settings the launcher manages in `server.properties` and beside it, for
/// the server's folder.
pub fn configure_script(target: &Target) -> String {
    format!(
        "sh islet.sh set-prop server-port {port} && sh islet.sh set-prop online-mode true && echo {keep} > .islet/keep && sh islet.sh memory {memory}",
        port = target.game_port,
        keep = target.keep_backups.clamp(1, 100),
        memory = target.memory_mb,
    )
}

/// Starting at boot and the nightly backup, for the server's folder. Prints
/// "none" on a host that has neither cron nor systemd for it.
pub fn schedule_script(target: &Target) -> String {
    format!("sh islet.sh schedule {} {}", u8::from(target.autostart), u8::from(target.daily_backup))
}

/// The newest backup's name, checked to be one the script wrote.
pub fn backup_name(name: &str) -> AppResult<&str> {
    let ok = name.starts_with("backups/world-") && name.ends_with(".tar.gz") && name.len() < 80 && name["backups/".len()..].chars().all(|c| c.is_ascii_alphanumeric() || "-._".contains(c));
    if ok { Ok(name) } else { Err(AppError::new("remote", pick("备份文件名不对。", "That isn't a backup file."))) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn login_requires_native_approval_or_a_matching_pin() {
        use russh::keys::{PrivateKey, ssh_key::private::Ed25519Keypair};
        use russh::server;
        use std::sync::atomic::{AtomicBool, Ordering};

        struct TestServer(Arc<AtomicBool>);
        impl server::Handler for TestServer {
            type Error = russh::Error;
            async fn auth_password(&mut self, _: &str, _: &str) -> Result<server::Auth, Self::Error> {
                self.0.store(true, Ordering::SeqCst);
                Ok(server::Auth::Accept)
            }
        }

        for (pin_matches, changed_login, approved, expect_login) in [
            (None, false, false, false),
            (None, false, true, true),
            (Some(false), false, true, false),
            (Some(true), false, false, true),
            (Some(true), true, false, false),
        ] {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let key = PrivateKey::from(Ed25519Keypair::from_seed(&[17; 32]));
            let fingerprint = key.public_key().fingerprint(HashAlg::Sha256).to_string();
            let target = Target {
                host: "127.0.0.1".into(), port: listener.local_addr().unwrap().port(), dir: "test".into(),
                fingerprint: pin_matches.map(|matches| if matches { fingerprint.clone() } else { "a different host key".into() }),
                ..Default::default()
            };
            let logged_in = Arc::new(AtomicBool::new(false));
            let server = TestServer(logged_in.clone());
            let task = tokio::spawn(async move {
                let (socket, _) = listener.accept().await.unwrap();
                let config = server::Config { keys: vec![key], ..Default::default() };
                if let Ok(session) = server::run_stream(Arc::new(config), socket, server).await {
                    let _ = session.await;
                }
            });
            let result = Session::connect_confirmed(&target, Some("test fixture"), changed_login, |seen| {
                assert!(pin_matches.is_none() || changed_login);
                assert_eq!(seen, fingerprint);
                assert!(!logged_in.load(Ordering::SeqCst));
                std::future::ready(approved)
            }).await;
            assert_eq!(result.is_ok(), expect_login);
            if let Ok(session) = result { session.close().await }
            tokio::time::timeout(Duration::from_secs(5), task).await.unwrap().unwrap();
            assert_eq!(logged_in.load(Ordering::SeqCst), expect_login);
        }
    }

    #[test]
    fn quoting_survives_quotes() {
        assert_eq!(quote("it's"), r"'it'\''s'");
    }

    #[test]
    fn folders_are_checked() {
        for good in ["islet/survival", "/srv/mc", "mc-1.21_a"] {
            assert!(safe_dir(good).is_ok(), "{good}");
        }
        for bad in ["", "a b", "../x", "x/../y", "a'b", "-rf", "/", "$(id)"] {
            assert!(safe_dir(bad).is_err(), "{bad}");
        }
        assert_eq!(default_dir("My Survival!", "abc"), "islet/my-survival");
        assert_eq!(default_dir("生存", "0f3a9b2c-11"), "islet/world-0f3a9b2c");
    }

    #[test]
    fn addresses_for_friends() {
        let mut target = Target { host: "1.2.3.4".into(), ..Default::default() };
        assert_eq!(target.public_address(), "1.2.3.4");
        target.game_port = 25570;
        assert_eq!(target.public_address(), "1.2.3.4:25570");
        target.host = "2001:db8::1".into();
        assert_eq!(target.public_address(), "[2001:db8::1]:25570");
        target.address = "mc.example.com".into();
        assert_eq!(target.public_address(), "mc.example.com");
    }

    #[test]
    fn java_versions_are_read() {
        assert_eq!(java_major(r#"openjdk version "21.0.4" 2024-07-16"#), Some(21));
        assert_eq!(java_major(r#"java version "1.8.0_402""#), Some(8));
        assert_eq!(java_major(r#"openjdk version "17" 2021-09-14"#), Some(17));
        assert_eq!(java_major("bash: java: command not found"), None);
    }

    #[test]
    fn probe_and_state_are_parsed() {
        let probe = parse_probe("os=Linux\narch=x86_64\nuid=1000\nhas=tar\nhas=curl\njava=java|openjdk version \"21.0.4\"\nfree=10485760\n");
        assert_eq!(probe.os, "Linux");
        assert!(!probe.root && probe.has("curl") && !probe.has("wget"));
        assert_eq!(probe.java, Some(("java".into(), 21)));
        assert_eq!(probe.free_mb, Some(10240));
        let state = parse_state("state=running\nready=1\nbackup=2048 backups/world-20261101-051700.tar.gz\nschedule=cron\n");
        assert!(state.running && state.ready);
        assert_eq!(state.backups, [("backups/world-20261101-051700.tar.gz".to_string(), 2048)]);
        assert!(backup_name("backups/world-20261101-051700.tar.gz").is_ok());
        assert!(backup_name("backups/../../etc/passwd").is_err());
    }

    #[test]
    fn updates_keep_the_world_and_drop_friend_packs() {
        let dir = tempfile::tempdir().unwrap();
        let server = dir.path().join("server");
        for file in ["mods/a.jar", "world/level.dat", "server.properties", "start.sh", "生存-给朋友.mrpack"] {
            let path = server.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, b"x").unwrap();
        }
        let names = |update: bool| {
            let archive = dir.path().join("a.tar.gz");
            pack(&server, &archive, update).unwrap();
            let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(std::fs::File::open(&archive).unwrap()));
            let mut names: Vec<String> = tar.entries().unwrap().map(|e| e.unwrap().path().unwrap().to_string_lossy().into_owned()).filter(|n| !n.ends_with('/')).collect();
            names.sort();
            names
        };
        assert_eq!(names(false), ["mods/a.jar", "server.properties", "start.sh", "world/level.dat"]);
        assert_eq!(names(true), ["mods/a.jar", "start.sh"]);
    }

    /// The deploy script itself, run by this computer's shell. It needs the
    /// commands a Linux host has.
    #[cfg(target_os = "linux")]
    mod deploying {
        use std::collections::BTreeMap;
        use std::os::unix::fs::PermissionsExt;
        use std::path::PathBuf;
        use std::process::{Command, Output, Stdio};
        use std::time::Instant;

        use super::*;

        const DIR: &str = "servers/it's here";

        struct Host(tempfile::TempDir);

        impl Drop for Host {
            fn drop(&mut self) {
                let _ = self.run(&here("sh islet.sh stop"), Stdio::null());
            }
        }

        /// A command in the server's folder.
        fn here(call: &str) -> String {
            format!("{}&& {call}", cd(DIR))
        }

        impl Host {
            fn new() -> Self {
                Self(tempfile::tempdir().unwrap())
            }

            fn dir(&self) -> PathBuf {
                self.0.path().join(DIR)
            }

            fn run(&self, script: &str, input: Stdio) -> Output {
                // Programs in bin/ go first, to stand in for the system's.
                let path = format!("{}:{}", self.0.path().join("bin").display(), std::env::var("PATH").unwrap());
                Command::new("/bin/sh").arg("-c").arg(script).env("HOME", self.0.path()).env("PATH", path).stdin(input).output().unwrap()
            }

            fn fails(&self, script: &str) -> String {
                let output = self.run(script, Stdio::null());
                assert!(!output.status.success(), "{output:?}");
                String::from_utf8(output.stderr).unwrap()
            }

            fn ok(&self, script: &str) -> String {
                let output = self.run(script, Stdio::null());
                assert!(output.status.success(), "{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
                String::from_utf8(output.stdout).unwrap()
            }

            fn write(&self, files: &[(&str, &str)]) {
                write(&self.dir(), files);
            }

            fn running(&self) -> bool {
                parse_state(&self.ok(&here("sh islet.sh status"))).running
            }

            /// Every file in the server's folder, but for the uploads and
            /// what running the server writes.
            fn files(&self) -> BTreeMap<String, String> {
                fn walk(root: &Path, dir: &Path, into: &mut BTreeMap<String, String>) {
                    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                        let path = entry.path();
                        let name = path.strip_prefix(root).unwrap().display().to_string();
                        if ["deploy-", "server.pid", "console.in", "lock", "last", "switching"].iter().any(|own| name.starts_with(&format!(".islet/{own}"))) || name.starts_with("logs") || name.starts_with("backups") {
                            continue;
                        }
                        if path.is_dir() {
                            walk(root, &path, into);
                        } else {
                            into.insert(name, std::fs::read_to_string(&path).unwrap());
                        }
                    }
                }
                let mut files = BTreeMap::new();
                walk(&self.dir(), &self.dir(), &mut files);
                files
            }

            /// Packs a server and gets it to the host.
            fn receive(&self, files: &[(&str, &str)], update: bool) -> Deploy {
                let work = tempfile::tempdir().unwrap();
                let (build, archive) = (work.path().join("build"), work.path().join("a.tar.gz"));
                write(&build, files);
                write(&build, &[("islet.sh", &script())]);
                let size = pack(&build, &archive, update).unwrap();
                let probe = parse_probe(&self.ok(&probe_script(DIR)));
                assert_eq!(probe.deployed, update);
                let upload = Deploy::new(DIR, &probe);
                assert!(!self.run(&upload.receive(size + 1), std::fs::File::open(&archive).unwrap().into()).status.success(), "a short upload is refused");
                assert!(self.run(&upload.receive(size), std::fs::File::open(&archive).unwrap().into()).status.success());
                upload
            }

            /// Ready for the switch.
            fn upload(&self, files: &[(&str, &str)], update: bool) -> Deploy {
                let upload = self.receive(files, update);
                self.ok(&upload.unpack());
                upload
            }

            /// Waits for the switch to end.
            fn watch(&self, upload: &Deploy) -> Switch {
                let asked = Instant::now();
                loop {
                    let switch = parse_switch(&self.ok(&upload.look(false)));
                    if switch.ended.is_some() {
                        return switch;
                    }
                    assert!(asked.elapsed() < Duration::from_secs(60), "{switch:?}");
                    std::thread::sleep(Duration::from_millis(50));
                }
            }

            fn switch(&self, upload: &Deploy, backup: bool, configure: &str) -> Switch {
                self.ok(&upload.begin(backup, configure));
                self.watch(upload)
            }

            fn work(&self, upload: &Deploy) -> PathBuf {
                self.dir().join(format!(".islet/deploy-{}", upload.task))
            }

            fn uploads_left(&self) -> usize {
                std::fs::read_dir(self.dir().join(".islet")).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("deploy-")).count()
            }
        }

        fn write(root: &Path, files: &[(&str, &str)]) {
            for (name, text) in files {
                let path = root.join(name);
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(path, text).unwrap();
            }
        }

        const SERVER_1: &str = "# first\nwhile read -r line; do [ \"$line\" = stop ] && exit 0; done\n";
        const SERVER_2: &str = "# second\nwhile read -r line; do [ \"$line\" = stop ] && exit 0; done\n";
        const FIRST: &[(&str, &str)] = &[
            ("start.sh", SERVER_1), ("server.properties", "motd=first\n"), ("mods/a b.jar", "a1"), ("mods/gone.jar", "x"),
            ("plugins/old.jar", "x"), ("config/same.toml", "s"), ("config/deep/changed.toml", "1"), ("libraries/lib.jar", "l"),
            ("world/level.dat", "w"), (VERSION_FILE, "1.20.1\n"),
        ];
        const SECOND: &[(&str, &str)] = &[
            ("start.sh", SERVER_2), ("server.properties", "motd=second\n"), ("mods/a b.jar", "a2"), ("plugins/new.jar", "n"),
            ("config/same.toml", "s"), ("config/deep/changed.toml", "2"), ("libraries/lib.jar", "l"), ("libraries/extra/more.jar", "m"),
            ("world/level.dat", "never"), (VERSION_FILE, "1.21\n"),
        ];

        /// A host with a server that runs.
        fn installed() -> Host {
            let host = Host::new();
            assert!(!parse_probe(&host.ok(&probe_script(DIR))).deployed);
            host.ok(&recover_script(DIR));
            assert!(!host.dir().exists(), "looking around makes nothing");
            let first = host.upload(FIRST, false);
            assert!(host.files().is_empty(), "nothing is in place before the switch");
            let switch = host.switch(&first, false, "sh islet.sh set-prop server-port 25570");
            assert_eq!((switch.ended, switch.backup), (Some(Ended::Ok), None), "{}", switch.detail);
            host.ok(&first.discard());
            assert_eq!(host.uploads_left(), 0);
            assert!(host.running());
            let files = host.files();
            for (name, text) in FIRST.iter().filter(|(name, _)| *name != "server.properties") {
                assert_eq!(files[*name], *text, "{name}");
            }
            // What the host adds by itself.
            host.write(&[("config/host.toml", "h"), ("plugins/Data/keep.jar", "k"), ("java/bin/java", "17"), ("ops.json", "[]")]);
            host
        }

        /// The old server is whole and runs, and nothing waits any more.
        fn as_before(host: &Host, before: &BTreeMap<String, String>) {
            assert_eq!(host.files(), *before);
            assert!(host.running());
            assert!(!host.dir().join(".islet/switching").exists());
        }

        #[test]
        fn an_update_replaces_what_it_brings_and_keeps_the_rest() {
            let host = installed();
            let probe = parse_probe(&host.ok(&probe_script(DIR)));
            assert!(probe.deployed && probe.version.as_deref() == Some("1.20.1"), "{probe:?}");
            let before = host.files();
            let second = host.upload(SECOND, true);
            // A Java that runs, as an archive with one folder around it.
            let work = tempfile::tempdir().unwrap();
            write(work.path(), &[("jdk/bin/java", "#!/bin/sh\nexit 0\n")]);
            std::fs::set_permissions(work.path().join("jdk/bin/java"), std::fs::Permissions::from_mode(0o755)).unwrap();
            let archive = work.path().join("jre.tar.gz");
            assert!(Command::new("tar").arg("-czf").arg(&archive).arg("-C").arg(work.path()).arg("jdk").status().unwrap().success());
            assert!(host.run(&second.receive_java(), std::fs::File::open(&archive).unwrap().into()).status.success());
            as_before(&host, &before);

            let switch = host.switch(&second, true, "true");
            assert_eq!(switch.ended, Some(Ended::Ok), "{switch:?}");
            let copy = switch.backup.expect("a copy of the world");
            assert!(host.running() && host.dir().join(&copy).is_file());
            host.ok(&second.discard());
            let files = host.files();
            for (name, text) in [
                ("start.sh", SERVER_2), ("server.properties", "motd=first\nserver-port=25570\n"), ("mods/a b.jar", "a2"), ("plugins/new.jar", "n"),
                ("plugins/Data/keep.jar", "k"), ("config/same.toml", "s"), ("config/deep/changed.toml", "2"), ("config/host.toml", "h"),
                ("libraries/extra/more.jar", "m"), ("world/level.dat", "w"), ("ops.json", "[]"), ("java/bin/java", "#!/bin/sh\nexit 0\n"),
                (VERSION_FILE, "1.21\n"),
            ] {
                assert_eq!(files.get(name).map(String::as_str), Some(text), "{name}");
            }
            assert!(!files.contains_key("mods/gone.jar") && !files.contains_key("plugins/old.jar"), "{files:?}");
            assert_eq!(host.uploads_left(), 0);
        }

        #[test]
        fn an_update_that_fails_puts_everything_back() {
            let host = installed();
            let before = host.files();
            // One of the files to move isn't there, with others moved already.
            let second = host.upload(SECOND, true);
            std::fs::remove_file(host.work(&second).join("new/config/deep/changed.toml")).unwrap();
            let switch = host.switch(&second, false, "true");
            assert_eq!((switch.ended, switch.at.as_str()), (Some(Ended::Failed), "replace"), "{switch:?}");
            assert!(switch.detail.contains("changed.toml"), "{switch:?}");
            as_before(&host, &before);
            host.ok(&second.discard());

            // Setting the server up fails after the files changed places.
            let third = host.upload(SECOND, true);
            let configure = "sh islet.sh set-prop motd edited && echo 3 > .islet/keep && echo edited >> start.sh && mkdir -p mods/made && rm -r mods && mkdir mods && echo no >&2 && false";
            let switch = host.switch(&third, false, configure);
            assert_eq!((switch.ended, switch.at.as_str(), switch.detail.as_str()), (Some(Ended::Failed), "configure", "no"));
            as_before(&host, &before);
            host.ok(&third.discard());

            // The new server doesn't start.
            let last = host.upload(SECOND, true);
            let switch = host.switch(&last, false, "rm start.sh");
            assert_eq!((switch.ended, switch.at.as_str()), (Some(Ended::Failed), "start"), "{switch:?}");
            as_before(&host, &before);
            host.ok(&last.discard());
            assert_eq!(host.uploads_left(), 0);
        }

        #[test]
        fn a_first_upload_that_fails_leaves_no_server() {
            let host = Host::new();
            let first = host.upload(FIRST, false);
            let switch = host.switch(&first, false, "echo 3 > .islet/keep; false");
            assert_eq!(switch.ended, Some(Ended::Failed), "{switch:?}");
            host.ok(&first.discard());
            assert!(host.files().is_empty(), "{:?}", host.files());
            assert!(!parse_probe(&host.ok(&probe_script(DIR))).deployed);
        }

        #[test]
        fn what_could_not_be_put_back_is_tried_again() {
            let host = installed();
            let before = host.files();
            let second = host.upload(SECOND, true);
            let deep = host.dir().join("config/deep");
            // The other files are back by the time this one can't be moved.
            let switch = host.switch(&second, false, "chmod 555 config/deep && false");
            assert_eq!(switch.ended, Some(Ended::Stuck), "{switch:?}");
            assert_eq!(host.files()["mods/a b.jar"], "a1");
            host.ok(&second.discard());
            host.fails(&recover_script(DIR));
            host.fails(&here("sh islet.sh start"));
            assert_eq!(host.files()["mods/a b.jar"], "a1", "what is back stays");
            std::fs::set_permissions(&deep, std::fs::Permissions::from_mode(0o755)).unwrap();
            host.ok(&recover_script(DIR));
            as_before(&host, &before);
            host.ok(&second.discard());
            assert_eq!(host.uploads_left(), 0);
        }

        #[test]
        fn a_switch_cut_off_is_finished_later() {
            let host = installed();
            let before = host.files();
            // The host kills it: at the next upload the old server is back.
            let second = host.upload(SECOND, true);
            let other = host.upload(SECOND, true);
            assert_eq!(host.switch(&second, false, "kill -9 $PPID").ended, Some(Ended::Gone));
            assert_eq!(host.files()["mods/a b.jar"], "a2");
            let refused = host.switch(&other, false, "true");
            assert_eq!((refused.ended, refused.at.as_str()), (Some(Ended::Failed), "lock"), "{refused:?}");
            assert_eq!(host.files()["mods/a b.jar"], "a2", "the other one's files stay");
            host.ok(&recover_script(DIR));
            as_before(&host, &before);
            assert_eq!(host.watch(&second).ended, Some(Ended::Failed));
            // It was made for the server before all that.
            let refused = host.switch(&other, false, "true");
            assert_eq!((refused.ended, refused.at.as_str()), (Some(Ended::Failed), "changed"), "{refused:?}");
            as_before(&host, &before);

            // The host restarts: so does the old server.
            let third = host.upload(SECOND, true);
            assert_eq!(host.switch(&third, false, "kill -9 $PPID").ended, Some(Ended::Gone));
            host.ok(&here("sh islet.sh start"));
            as_before(&host, &before);

            // Cut off when the new server had started: that one stays.
            let last = host.upload(SECOND, true);
            assert_eq!(host.switch(&last, false, "true").ended, Some(Ended::Ok));
            for noted in [true, false] {
                // Its process may not have been noted before the power cut.
                if !noted {
                    host.ok(&here("sh islet.sh stop"));
                }
                std::fs::remove_file(host.work(&last).join("result")).unwrap();
                std::fs::write(host.dir().join(".islet/switching"), format!("{}\n", last.task)).unwrap();
                assert_eq!(host.watch(&last).ended, Some(Ended::Gone));
                host.ok(&if noted { recover_script(DIR) } else { here("sh islet.sh start") });
                assert_eq!(host.watch(&last).ended, Some(Ended::Ok));
                assert!(host.running() && host.files()["mods/a b.jar"] == "a2");
            }
        }

        #[test]
        fn a_stop_that_goes_on_after_the_switch_was_killed_is_waited_for() {
            let host = Host::new();
            let slow = "while read -r line; do [ \"$line\" = stop ] && sleep 6 && exit 0; done\n";
            let first = host.upload(&[("start.sh", slow), ("mods/a.jar", "1")], false);
            assert_eq!(host.switch(&first, false, "true").ended, Some(Ended::Ok));
            host.ok(&first.discard());
            let before = host.files();
            let second = host.upload(SECOND, true);
            host.ok(&second.begin(false, "true"));
            while !host.work(&second).join("ran").exists() {
                std::thread::sleep(Duration::from_millis(50));
            }
            std::thread::sleep(Duration::from_millis(500));
            let killed = Command::new("pkill").arg("-9").arg("-f").arg(format!("^sh .*{}/worker", second.task)).status().unwrap();
            assert!(killed.success());
            // The old server still runs, but not for long.
            assert!(host.fails(&recover_script(DIR)).contains(UPLOAD_BUSY));
            let asked = Instant::now();
            while !host.run(&recover_script(DIR), Stdio::null()).status.success() {
                assert!(asked.elapsed() < Duration::from_secs(30));
            }
            std::thread::sleep(Duration::from_secs(2));
            as_before(&host, &before);
        }

        #[test]
        fn two_first_uploads_do_not_replace_each_other() {
            let host = Host::new();
            let (one, other) = (host.upload(FIRST, false), host.upload(SECOND, false));
            assert_eq!(host.switch(&one, false, "true").ended, Some(Ended::Ok));
            host.write(&[("world/level.dat", "played")]);
            let before = host.files();
            let refused = host.switch(&other, false, "true");
            assert_eq!((refused.ended, refused.at.as_str()), (Some(Ended::Failed), "changed"), "{refused:?}");
            as_before(&host, &before);
        }

        #[test]
        fn a_server_seen_half_in_place_is_not_taken_for_none() {
            let host = Host::new();
            let (one, mut other) = (host.upload(FIRST, false), host.upload(SECOND, false));
            assert_eq!(host.switch(&one, false, "true").ended, Some(Ended::Ok));
            let before = host.files();
            // Looked for before the server was there, and read after.
            let now = parse_probe(&host.ok(&probe_script(DIR)));
            assert_eq!((now.deployed, now.version.as_deref()), (true, Some("1.20.1")));
            other.seen = now.seen.replacen('1', "0", 1);
            assert_eq!(host.switch(&other, false, "true").at, "changed");
            as_before(&host, &before);
            // A version can have spaces in its name.
            host.write(&[(VERSION_FILE, "1.14 Pre-Release 1\n")]);
            assert_eq!(parse_probe(&host.ok(&probe_script(DIR))).version.as_deref(), Some("1.14 Pre-Release 1"));
            let update = host.upload(SECOND, true);
            assert_eq!(host.switch(&update, false, "true").ended, Some(Ended::Ok));
        }

        #[test]
        fn the_old_server_is_back_without_room_for_copies() {
            let host = installed();
            let before = host.files();
            write(host.0.path(), &[("bin/cp", "#!/bin/sh\n[ ! -e \"$HOME/full\" ] || { echo full >&2; exit 1; }\nexec /usr/bin/env PATH=/usr/bin:/bin cp \"$@\"\n")]);
            std::fs::set_permissions(host.0.path().join("bin/cp"), std::fs::Permissions::from_mode(0o755)).unwrap();
            let second = host.upload(SECOND, true);
            let switch = host.switch(&second, false, "touch \"$HOME/full\"; echo edited >> server.properties; echo 3 > .islet/keep; false");
            assert_eq!(switch.ended, Some(Ended::Failed), "{switch:?}");
            as_before(&host, &before);
        }

        #[test]
        fn an_end_that_was_told_is_known_after_a_cut() {
            let host = installed();
            let second = host.upload(SECOND, true);
            // Clearing away takes long, and is cut off.
            write(host.0.path(), &[("bin/rm", "#!/bin/sh\ncase \"$*\" in *.islet/switching*) kill -9 $PPID; exit 1 ;; esac\nexec /usr/bin/env PATH=/usr/bin:/bin rm \"$@\"\n")]);
            std::fs::set_permissions(host.0.path().join("bin/rm"), std::fs::Permissions::from_mode(0o755)).unwrap();
            assert_eq!(host.switch(&second, false, "true").ended, Some(Ended::Ok));
            std::fs::remove_file(host.0.path().join("bin/rm")).unwrap();
            assert!(host.dir().join(".islet/switching").exists());
            host.ok(&recover_script(DIR));
            assert!(host.running() && host.files()["mods/a b.jar"] == "a2");
            assert!(!host.dir().join(".islet/switching").exists());
        }

        #[test]
        fn saving_is_turned_on_again_after_a_copy() {
            let host = Host::new();
            let start = "while read -r line; do echo \"$line\" >> said; case \"$line\" in stop) exit 0 ;; save-all*) echo 'Saved the game' ;; esac; done\n";
            host.write(&[("start.sh", start), ("islet.sh", &script()), ("world/level.dat", "w")]);
            host.ok(&here("sh islet.sh start"));
            host.ok(&here("sh islet.sh backup"));
            let said = || std::fs::read_to_string(host.dir().join("said")).unwrap();
            assert_eq!(said(), "save-off\nsave-all flush\nsave-on\n");
            // Also when the copy is ended.
            write(host.0.path(), &[("bin/tar", "#!/bin/sh\nkill -TERM $PPID\nsleep 1\n")]);
            std::fs::set_permissions(host.0.path().join("bin/tar"), std::fs::Permissions::from_mode(0o755)).unwrap();
            host.fails(&here("sh islet.sh backup"));
            std::thread::sleep(Duration::from_millis(300));
            assert!(said().ends_with("save-off\nsave-all flush\nsave-on\n") && said().lines().count() == 6, "{}", said());
        }

        #[test]
        fn saving_is_turned_on_again_by_a_server_that_was_slow() {
            let host = Host::new();
            // Leaves its console full and unread for a while.
            let start = "while read -r line; do [ -n \"$line\" ] && echo \"$line\" >> said; case \"$line\" in stop) exit 0 ;; save-all*) yes '' | head -c 65536 | dd of=.islet/console.in bs=65536 iflag=fullblock conv=notrunc 2>/dev/null; echo 'Saved the game'; touch full; sleep 9 ;; esac; done\n";
            host.write(&[("start.sh", start), ("islet.sh", &script()), ("world/level.dat", "w")]);
            host.ok(&here("sh islet.sh start"));
            let mut backup = Command::new("/bin/sh").arg("-c").arg(here("exec sh islet.sh backup")).env("HOME", host.0.path()).spawn().unwrap();
            while !host.dir().join("full").exists() {
                std::thread::sleep(Duration::from_millis(50));
            }
            std::thread::sleep(Duration::from_secs(3));
            // As when the connection is lost while it tries again.
            while backup.try_wait().unwrap().is_none() {
                let _ = Command::new("kill").args(["-TERM", &backup.id().to_string()]).stderr(Stdio::null()).status();
                std::thread::sleep(Duration::from_millis(300));
            }
            let asked = Instant::now();
            while !std::fs::read_to_string(host.dir().join("said")).unwrap().ends_with("save-on\n") {
                assert!(asked.elapsed() < Duration::from_secs(20));
                std::thread::sleep(Duration::from_millis(100));
            }
        }

        #[test]
        fn a_read_only_folder_in_the_upload_does_not_keep_the_old_server_down() {
            let host = installed();
            let before = host.files();
            let mut files = SECOND.to_vec();
            files.push(("java/bin/java", "21"));
            let second = host.upload(&files, true);
            let switch = host.switch(&second, false, "chmod 555 java/bin && false");
            assert_eq!((switch.ended, switch.at.as_str()), (Some(Ended::Failed), "configure"), "{switch:?}");
            as_before(&host, &before);
            assert!(!host.work(&second).join("new").exists());
        }

        #[test]
        fn a_new_file_that_cannot_be_moved_away_keeps_its_place() {
            let host = installed();
            let before = host.files();
            let second = host.upload(SECOND, true);
            let deep = host.work(&second).join("new/config/deep");
            let switch = host.switch(&second, false, &format!("chmod 555 '.islet/deploy-{}/new/config/deep' && false", second.task));
            assert_eq!(switch.ended, Some(Ended::Stuck), "{switch:?}");
            for _ in 0..2 {
                host.fails(&recover_script(DIR));
                assert_eq!(host.files()["config/deep/changed.toml"], "2");
            }
            // The script that heeds the marker stays as long.
            host.fails(&here("sh islet.sh start"));
            std::fs::set_permissions(&deep, std::fs::Permissions::from_mode(0o755)).unwrap();
            host.ok(&recover_script(DIR));
            as_before(&host, &before);
        }

        #[test]
        fn the_end_is_told_on_a_full_disk() {
            let host = installed();
            let before = host.files();
            let second = host.upload(SECOND, true);
            let switch = host.switch(&second, false, &format!("ln -s /dev/full '.islet/deploy-{}/result.new' && false", second.task));
            assert_eq!(switch.ended, Some(Ended::Failed), "{switch:?}");
            as_before(&host, &before);
            // Half a result is none.
            std::fs::write(host.work(&second).join("result"), "").unwrap();
            assert_eq!(host.watch(&second).ended, Some(Ended::Failed));
        }

        #[test]
        fn a_command_does_not_wait_for_a_server_that_reads_no_more() {
            let host = Host::new();
            host.write(&[("start.sh", "exec 3<&-; exec sleep 60 </dev/null\n"), ("islet.sh", &script())]);
            host.ok(&here("sh islet.sh start"));
            std::thread::sleep(Duration::from_millis(300));
            let group = std::fs::read_to_string(host.dir().join(".islet/server.pid")).unwrap();
            // What held the pipe open is gone, the server isn't.
            let _ = Command::new("kill").args(["-9", group.trim()]).status().unwrap();
            let asked = Instant::now();
            host.run(&here("sh islet.sh cmd list"), Stdio::null());
            assert!(asked.elapsed() < Duration::from_secs(8));
            let _ = Command::new("kill").args(["-9", "--", &format!("-{}", group.trim())]).status().unwrap();
        }

        #[test]
        fn uploads_take_turns() {
            let host = installed();
            let (one, other) = (host.upload(SECOND, true), host.upload(SECOND, true));
            host.ok(&one.begin(false, "sleep 20"));
            host.ok(&one.discard());
            assert!(host.fails(&recover_script(DIR)).contains(UPLOAD_BUSY));
            let refused = host.switch(&other, false, "true");
            assert!(refused.ended == Some(Ended::Failed) && refused.detail.contains(UPLOAD_BUSY), "{refused:?}");
            host.ok(&other.discard());
            assert_eq!(host.watch(&one).ended, Some(Ended::Ok), "clearing away waits for it");
        }

        #[test]
        fn copying_the_world_can_be_cancelled() {
            let host = installed();
            let before = host.files();
            let tar = host.0.path().join("bin/tar");
            write(host.0.path(), &[("bin/tar", "#!/bin/sh\ncase \"$*\" in *backups/*) echo part > \"$2\"; sleep 60 ;; esac\nexec /usr/bin/env PATH=/usr/bin:/bin tar \"$@\"\n")]);
            std::fs::set_permissions(&tar, std::fs::Permissions::from_mode(0o755)).unwrap();
            let second = host.upload(SECOND, true);
            host.ok(&second.begin(true, "true"));
            while parse_switch(&host.ok(&second.look(false))).stage != "backup" {
                std::thread::sleep(Duration::from_millis(50));
            }
            assert!(!host.running());
            host.ok(&second.look(true));
            let asked = Instant::now();
            assert_eq!(host.watch(&second).ended, Some(Ended::Cancelled));
            assert!(asked.elapsed() < Duration::from_secs(20));
            as_before(&host, &before);
        }

        #[test]
        fn an_update_needs_to_find_the_world() {
            let host = installed();
            let versions = |world: &str| {
                let second = host.upload(SECOND, true);
                host.write(&[("server.properties", world)]);
                let switch = host.switch(&second, true, "true");
                host.ok(&second.discard());
                switch
            };
            for unknown in ["level-name=other\n", "level-name=../world\n", "level-name=/srv/world\n"] {
                let switch = versions(unknown);
                assert_eq!((switch.ended, switch.at.as_str()), (Some(Ended::Failed), "backup"), "{unknown}{switch:?}");
                assert!(host.running() && host.files()["mods/a b.jar"] == "a1");
            }
            let listed = |world: &str| {
                let switch = versions(world);
                assert_eq!(switch.ended, Some(Ended::Ok), "{world}{switch:?}");
                let copy = host.dir().join(switch.backup.unwrap());
                String::from_utf8(Command::new("tar").arg("-tzf").arg(copy).output().unwrap().stdout).unwrap()
            };
            assert!(listed("level-name = world\r\n").contains("world/level.dat"));
            host.write(&[("worlds/main/level.dat", "m"), ("世界 é/level.dat", "c")]);
            assert!(listed("level-name=worlds/main\n").contains("worlds/main/level.dat"));
            // On a disk of its own.
            write(host.0.path(), &[("disk/level.dat", "d"), ("disk/region/r.mca", "r")]);
            std::os::unix::fs::symlink(host.0.path().join("disk"), host.dir().join("linked")).unwrap();
            assert!(listed("level-name=linked\n").contains("linked/region/r.mca"));
            host.write(&[("server.properties", "level-name=\\u4E16\\u754C \\u00e9\n")]);
            // This server doesn't answer the command that saves the world.
            host.ok(&here("sh islet.sh stop"));
            assert!(host.ok(&here("sh islet.sh backup")).starts_with("backups/world-"), "names in escapes are read");
        }

        #[test]
        fn names_the_lists_cannot_hold_are_refused() {
            let host = installed();
            let before = host.files();
            let mut files = SECOND.to_vec();
            files.push(("config/two\nlines", "x"));
            assert!(host.fails(&host.receive(&files, true).unpack()).contains("line break"));
            host.write(&[("plugins/two\nlines.jar", "x")]);
            assert!(host.fails(&host.receive(SECOND, true).unpack()).contains("line break"));
            std::fs::remove_file(host.dir().join("plugins/two\nlines.jar")).unwrap();
            as_before(&host, &before);
        }

        #[test]
        fn backups_from_before_updates_are_counted_apart() {
            let host = installed();
            host.write(&[("server.properties", "level-name=world\n"), ("world_nether/DIM-1/r.mca", "n")]);
            for day in 1..=9 {
                host.write(&[(&format!("backups/world-2026010{day}-051700.tar.gz"), "nightly"), (&format!("backups/world-update-2026010{day}-120000.tar.gz"), "update")]);
            }
            host.write(&[("backups/world-update-20250101-120000.tar.gz.part", "cut off")]);
            let made = host.switch(&host.upload(SECOND, true), true, "true").backup.unwrap();
            assert!(!host.dir().join("backups/world-update-20250101-120000.tar.gz.part").exists());
            let files = |kind: &str| std::fs::read_dir(host.dir().join("backups")).unwrap().flatten().map(|e| e.file_name().into_string().unwrap()).filter(|n| n.starts_with(kind)).collect::<Vec<_>>();
            assert_eq!(files("world-2").len(), 9, "the nightly ones stay");
            assert_eq!(files("world-update-").len(), 2);
            let listed = Command::new("tar").arg("-tzf").arg(host.dir().join(&made)).output().unwrap();
            let listed = String::from_utf8(listed.stdout).unwrap();
            assert!(listed.contains("world/level.dat") && listed.contains("world_nether/DIM-1/r.mca"), "{listed}");
        }

        #[test]
        fn a_server_that_cannot_be_noted_never_starts() {
            let host = installed();
            host.ok(&here("sh islet.sh stop"));
            host.write(&[("start.sh", "echo ran > ran\n"), (".islet/server.pid.new/in/the/way", "")]);
            assert!(host.fails(&here("sh islet.sh start")).contains("couldn't be started"));
            assert!(!host.dir().join("ran").exists());
            std::fs::remove_dir_all(host.dir().join(".islet/server.pid.new")).unwrap();
        }

        #[test]
        fn stopping_waits_for_everything_the_server_started() {
            let host = Host::new();
            // Ends when told to, but what it started goes on writing.
            let start = "#!/bin/sh\n(i=0; while [ $i -lt 25 ]; do echo x >> writes; i=$((i + 1)); sleep 0.1; done) &\nwhile read -r line; do [ \"$line\" = stop ] && exit 0; done\n";
            host.write(&[("start.sh", start), ("islet.sh", &script())]);
            host.ok(&here("sh islet.sh start"));
            let writes = host.dir().join("writes");
            while !writes.exists() {
                std::thread::sleep(Duration::from_millis(20));
            }
            host.ok(&here("sh islet.sh stop"));
            assert_eq!(std::fs::read_to_string(&writes).unwrap().lines().count(), 25);
            assert!(!host.running());
        }
    }

    #[test]
    fn control_script_uses_unix_line_endings() {
        let s = script();
        assert!(s.starts_with("#!/bin/sh\n"), "islet.sh should start with a Unix shebang");
        assert!(!s.contains('\r'), "islet.sh must not contain CR bytes");
        assert_eq!(normalize_unix_script("#!/bin/sh\r\necho ok\r\n"), "#!/bin/sh\necho ok\n");
        assert_eq!(normalize_unix_script("a\rb\r\nc\n"), "a\nb\nc\n");
    }
}
