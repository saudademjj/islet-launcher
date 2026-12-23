//! A world deployed to a Linux host over SSH, end to end: a throwaway sshd
//! on this machine (its own host key and authorized keys, nothing of the
//! user's touched) takes a Fabric server, which is then started, commanded,
//! backed up, updated and stopped; a friend imports the pack it left and
//! gets missing mods back before joining. Needs Linux with OpenSSH and
//! downloads Minecraft and a Java 17:
//!
//! `cargo test --test remote -- --ignored --nocapture`
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use async_channel::Receiver;
use islet::core::instances::ServerProject;
use islet::core::paths::AppPaths;
use islet::core::remote::{Session, Target};
use islet::core::server_pack::ServerOptions;
use islet::core::settings::{DownloadSource, Settings};
use islet::services::{AppServices, DeployOptions, FileOperation, UiEvent};

/// Needs Java 17, so the host gets one installed.
const VERSION: &str = "1.20.1";

struct Sshd(Child);

impl Drop for Sshd {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn keygen(file: &Path) {
    let status = Command::new("ssh-keygen").args(["-q", "-t", "ed25519", "-N", "", "-f"]).arg(file).status().unwrap();
    assert!(status.success());
}

/// sshd on 127.0.0.1:`port` that lets in only the key at `dir/client`.
fn sshd(dir: &Path, port: u16) -> Sshd {
    keygen(&dir.join("host"));
    keygen(&dir.join("client"));
    std::fs::copy(dir.join("client.pub"), dir.join("authorized_keys")).unwrap();
    let config = dir.join("sshd_config");
    std::fs::write(
        &config,
        format!(
            "Port {port}\nListenAddress 127.0.0.1\nHostKey {d}/host\nAuthorizedKeysFile {d}/authorized_keys\nPidFile {d}/sshd.pid\nPasswordAuthentication no\nKbdInteractiveAuthentication no\nUsePAM no\nStrictModes no\n",
            d = dir.display()
        ),
    )
    .unwrap();
    let child = Command::new("/usr/sbin/sshd").args(["-D", "-e", "-f"]).arg(&config).stdout(Stdio::null()).spawn().unwrap();
    let started = Instant::now();
    while std::net::TcpStream::connect(("127.0.0.1", port)).is_err() {
        assert!(started.elapsed() < Duration::from_secs(10), "sshd didn't start");
        std::thread::sleep(Duration::from_millis(100));
    }
    Sshd(child)
}

fn wait<T>(events: &Receiver<UiEvent>, runtime: &tokio::runtime::Runtime, what: &str, limit: Duration, mut pick: impl FnMut(UiEvent) -> Option<T>) -> T {
    let started = Instant::now();
    loop {
        let left = limit.checked_sub(started.elapsed()).unwrap_or_else(|| panic!("timed out waiting for {what}"));
        match runtime.block_on(async { tokio::time::timeout(left, events.recv()).await }) {
            Ok(Ok(event)) => {
                if let Some(found) = pick(event) {
                    return found;
                }
            }
            _ => panic!("timed out waiting for {what}"),
        }
    }
}

fn operation(events: &Receiver<UiEvent>, runtime: &tokio::runtime::Runtime) -> String {
    wait(events, runtime, "the operation", Duration::from_secs(30 * 60), |event| match event {
        UiEvent::RemoteProgress { stage, done, total, .. } => {
            println!("  {stage} {done}/{total}");
            None
        }
        UiEvent::OperationComplete { result, .. } => Some(result.unwrap_or_else(|error| panic!("operation failed: {error:?}"))),
        _ => None,
    })
}

/// The newest Fabric API for the version, from Modrinth.
fn fabric_api(runtime: &tokio::runtime::Runtime, into: &Path) {
    modrinth(runtime, "fabric-api", "fabric", into);
}

/// The newest file of a Modrinth project for the version and loader.
fn modrinth(runtime: &tokio::runtime::Runtime, project: &str, loader: &str, into: &Path) -> String {
    let url = format!("https://api.modrinth.com/v2/project/{project}/version?loaders=[\"{loader}\"]&game_versions=[\"{VERSION}\"]");
    let (name, bytes) = runtime.block_on(async {
        let client = reqwest::Client::builder().user_agent("saudademjj/islet-launcher e2e").build().unwrap();
        let versions: serde_json::Value = client.get(url).send().await.unwrap().error_for_status().unwrap().json().await.unwrap();
        let file = &versions[0]["files"][0];
        let bytes = client.get(file["url"].as_str().unwrap()).send().await.unwrap().bytes().await.unwrap();
        (file["filename"].as_str().unwrap().to_string(), bytes)
    });
    std::fs::create_dir_all(into).unwrap();
    std::fs::write(into.join(&name), bytes).unwrap();
    name
}

/// Runs `islet.sh` in a server folder, as someone would after uploading it.
fn islet(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("sh").arg("islet.sh").args(args).current_dir(dir).output().unwrap();
    let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    assert!(out.status.success(), "islet.sh {args:?} failed:\n{text}");
    text
}

#[test]
#[ignore = "runs sshd and a Minecraft server; downloads about 300 MB"]
fn deploy_manage_update_and_join() {
    let root = tempfile::tempdir().unwrap();
    let ssh = root.path().join("ssh");
    std::fs::create_dir_all(&ssh).unwrap();
    let ssh_port = 22000 + (std::process::id() % 1000) as u16;
    let game_port = 25600 + (std::process::id() % 300) as u16;
    let _sshd = sshd(&ssh, ssh_port);

    let paths = AppPaths::from_root(root.path().join("data")).unwrap();
    let settings = Settings { download_source: DownloadSource::Official, ..Settings::default() };
    std::fs::write(paths.settings_file(), serde_json::to_vec(&settings).unwrap()).unwrap();
    let (sender, events) = async_channel::unbounded();
    let services = AppServices::new(paths.clone(), sender).unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();

    let world = services.create_instance("Remote", VERSION, "release").unwrap();
    services.configure_instance(&world.id, "Remote", None, None, "fabric").unwrap();
    fabric_api(&runtime, &paths.instance_game_dir(&world.id).join("mods"));
    services.install_instance(&world.id).unwrap();
    wait(&events, &runtime, "the install", Duration::from_secs(30 * 60), |event| match event {
        UiEvent::InstallComplete { instance_id, .. } if instance_id == world.id => Some(()),
        UiEvent::InstallError { error, .. } => panic!("install failed: {error:?}"),
        _ => None,
    });

    // Connect: the host key is remembered.
    let host_dir = root.path().join("host").join("server");
    let target = Target {
        host: "127.0.0.1".into(),
        port: ssh_port,
        user: std::env::var("USER").unwrap(),
        auth: "key".into(),
        key_path: Some(ssh.join("client").display().to_string()),
        dir: host_dir.display().to_string(),
        game_port,
        memory_mb: 1536,
        ..Target::default()
    };
    let probe = runtime.block_on(services.remote_connect(&world.id, target.clone(), None, |_| std::future::ready(true))).unwrap();
    println!("probe: {probe:?}");
    assert_eq!(probe.os, "Linux");
    assert!(!probe.deployed);
    let info = services.remote_info(&world.id).unwrap();
    assert!(info.target.as_ref().unwrap().fingerprint.as_deref().unwrap().starts_with("SHA256:"));

    // A host with another key is refused.
    let mut forged = info.target.clone().unwrap();
    forged.fingerprint = Some("SHA256:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA".into());
    assert!(runtime.block_on(Session::connect(&forged, None)).is_err(), "a changed host key must stop the connection");

    // Deploy: Java 17 goes on the host, the server starts and answers.
    services.file_operation(&world.id, FileOperation::DeployServer { options: DeployOptions { accept_eula: true, world: None } }).unwrap();
    println!("deploy: {}", operation(&events, &runtime));
    assert!(host_dir.join("java/bin/java").exists(), "Java 17 was installed in the server folder");
    let status = runtime.block_on(services.remote_status(&world.id)).unwrap();
    assert!(status.state.running && status.state.ready, "{status:?}");
    assert!(status.ping.is_some(), "the server answers at {}", status.address);
    let pack = services.remote_info(&world.id).unwrap().pack.expect("a pack for friends");

    // Console, backup, download.
    runtime.block_on(services.remote_command(&world.id, "say hello from islet")).unwrap();
    std::thread::sleep(Duration::from_secs(2));
    let log = runtime.block_on(services.remote_log(&world.id, 50)).unwrap();
    assert!(log.contains("hello from islet"), "{log}");
    let backup = runtime.block_on(services.remote_action(&world.id, "backup")).unwrap();
    let status = runtime.block_on(services.remote_status(&world.id)).unwrap();
    assert_eq!(status.state.backups.len(), 1, "{backup}");
    let copy = root.path().join("backup.tar.gz");
    runtime.block_on(services.remote_download_backup(&world.id, &status.state.backups[0].0, &copy)).unwrap();
    let names: Vec<String> = tar::Archive::new(flate2::read::GzDecoder::new(std::fs::File::open(&copy).unwrap()))
        .entries()
        .unwrap()
        .map(|e| e.unwrap().path().unwrap().display().to_string())
        .collect();
    assert!(names.iter().any(|n| n == "world/level.dat"), "{names:?}");

    // The host's own edits and the world survive an update.
    std::fs::write(host_dir.join("ops.json"), "[]").unwrap();
    let properties = std::fs::read_to_string(host_dir.join("server.properties")).unwrap();
    std::fs::write(host_dir.join("server.properties"), properties.replace("motd=", "motd=kept-by-host ")).unwrap();
    std::fs::write(host_dir.join("mods/stale.jar"), b"old").unwrap();

    // An update that fails halfway: a plugin that can't be moved out of the
    // way. The old server is whole again, and runs.
    let allow = |mode: &str, dir: &Path| assert!(Command::new("chmod").arg(mode).arg(dir).status().unwrap().success());
    let plugins = host_dir.join("plugins");
    std::fs::create_dir_all(&plugins).unwrap();
    std::fs::write(plugins.join("stuck.jar"), b"old").unwrap();
    allow("555", &plugins);
    services.file_operation(&world.id, FileOperation::DeployServer { options: DeployOptions { accept_eula: true, world: None } }).unwrap();
    let error = wait(&events, &runtime, "the failed update", Duration::from_secs(10 * 60), |event| match event {
        UiEvent::OperationComplete { result, .. } => Some(result.unwrap_err()),
        _ => None,
    });
    println!("failed update: {error:?}");
    assert!(error.message.contains("已经恢复成原来的服务器"), "{error:?}");
    assert!(host_dir.join("mods/stale.jar").exists());
    assert!(runtime.block_on(services.remote_status(&world.id)).unwrap().state.running);
    allow("755", &plugins);
    std::fs::remove_dir_all(&plugins).unwrap();

    // As if another game version ran there: its world is copied first.
    std::fs::write(host_dir.join(".islet/version"), "1.0\n").unwrap();
    services.file_operation(&world.id, FileOperation::DeployServer { options: DeployOptions { accept_eula: true, world: None } }).unwrap();
    println!("update: {}", operation(&events, &runtime));
    let backups = runtime.block_on(services.remote_status(&world.id)).unwrap().state.backups;
    assert!(backups.iter().any(|(name, _)| name.starts_with("backups/world-update-")), "{backups:?}");
    assert!(std::fs::read_to_string(host_dir.join("server.properties")).unwrap().contains("kept-by-host"));
    assert!(host_dir.join("world/level.dat").exists());
    assert!(!host_dir.join("mods/stale.jar").exists(), "mods are replaced, not merged");

    // Stop.
    runtime.block_on(services.remote_action(&world.id, "stop")).unwrap();
    assert!(!runtime.block_on(services.remote_status(&world.id)).unwrap().state.running);

    // A friend imports the pack: nothing is missing until a mod goes.
    let before: Vec<String> = services.snapshot().instances.into_iter().map(|i| i.id).collect();
    services.file_operation(&world.id, FileOperation::ImportPack { path: pack.into() }).unwrap();
    operation(&events, &runtime);
    let friend = services.snapshot().instances.into_iter().find(|i| !before.contains(&i.id)).expect("the imported world");
    services.install_instance(&friend.id).unwrap();
    wait(&events, &runtime, "the friend's install", Duration::from_secs(30 * 60), |event| match event {
        UiEvent::InstallComplete { instance_id, .. } if instance_id == friend.id => Some(()),
        UiEvent::InstallError { error, .. } => panic!("install failed: {error:?}"),
        _ => None,
    });
    let address = format!("127.0.0.1:{game_port}");
    assert!(services.check_server_mods(&friend.id, &address).unwrap().is_none());
    let mods = paths.instance_game_dir(&friend.id).join("mods");
    let api = mods.read_dir().unwrap().flatten().find(|e| e.file_name().to_string_lossy().starts_with("fabric-api")).unwrap().path();
    std::fs::remove_file(&api).unwrap();
    let check = services.check_server_mods(&friend.id, &address).unwrap().expect("fabric-api is missing");
    assert!(check.fixable, "{check:?}");
    services.file_operation(&friend.id, FileOperation::FixServerMods { address: address.clone() }).unwrap();
    println!("fix: {}", operation(&events, &runtime));
    assert!(services.check_server_mods(&friend.id, &address).unwrap().is_none());
    assert!(api.exists());

    services.remote_forget(&world.id, &services.remote_info(&world.id).unwrap().target.unwrap()).unwrap();
    assert!(services.remote_info(&world.id).unwrap().target.is_none());
}

#[test]
#[ignore = "runs sshd and two Paper servers; downloads about 250 MB"]
fn paper_project_kit_and_deploy() {
    let root = tempfile::tempdir().unwrap();
    let ssh = root.path().join("ssh");
    std::fs::create_dir_all(&ssh).unwrap();
    let ssh_port = 23000 + (std::process::id() % 1000) as u16;
    let game_port = 25900 + (std::process::id() % 300) as u16;
    let _sshd = sshd(&ssh, ssh_port);

    let paths = AppPaths::from_root(root.path().join("data")).unwrap();
    let settings = Settings { download_source: DownloadSource::Official, ..Settings::default() };
    std::fs::write(paths.settings_file(), serde_json::to_vec(&settings).unwrap()).unwrap();
    let (sender, events) = async_channel::unbounded();
    let services = AppServices::new(paths.clone(), sender).unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();

    // A Paper project with a plugin: no install, never in the world list.
    let project = services.create_server_project("Paper", VERSION, "paper").unwrap();
    let settings = ServerProject { motd: "Islet Paper".into(), port: game_port, online_mode: true, memory_mb: 0, ..ServerProject::default() };
    services.configure_server_project(&project.id, "Paper", VERSION, "paper", settings).unwrap();
    let plugin = modrinth(&runtime, "chunky", "paper", &paths.instance_game_dir(&project.id).join("mods"));
    assert!(services.install_instance(&project.id).is_err(), "a project is never installed or played");

    // Exported: the server, its plugin and the deploy kit.
    let kit = root.path().join("kit");
    std::fs::create_dir_all(&kit).unwrap();
    let options = ServerOptions { accept_eula: true, memory_mb: 0, world: None, port: game_port, online_mode: true, client_pack: false, address: String::new(), ..Default::default() };
    services.file_operation(&project.id, FileOperation::ExportServer { destination: kit.clone(), options }).unwrap();
    println!("export: {}", operation(&events, &runtime));
    for file in ["server.jar", "start.sh", "start.bat", "islet.sh", ".islet/java-x86_64", ".islet/java-aarch64", "eula.txt"] {
        assert!(kit.join(file).exists(), "{file} is in the kit");
    }
    assert!(kit.join("plugins").join(&plugin).exists(), "the plugin goes into plugins/");
    assert!(!kit.join("mods").exists());
    assert!(kit.join(format!("cache/mojang_{VERSION}.jar")).exists(), "Paper doesn't fetch the game again");
    assert!(std::fs::read_to_string(kit.join("start.sh")).unwrap().contains("MC_MEMORY=\"${MC_MEMORY:-auto}\""));
    let properties = std::fs::read_to_string(kit.join("server.properties")).unwrap();
    assert!(properties.contains("motd=Islet Paper") && properties.contains(&format!("server-port={game_port}")), "{properties}");

    // `sh islet.sh setup` by hand: Java, schedule, start.
    let setup = islet(&kit, &["setup"]);
    println!("setup: {setup}");
    assert!(setup.contains(&format!("running on port {game_port}")), "{setup}");
    assert!(kit.join("java/bin/java").exists());
    let log = std::fs::read_to_string(kit.join("logs/latest.log")).unwrap();
    assert!(log.contains("Enabling Chunky"), "the plugin loads:\n{log}");
    assert!(std::net::TcpStream::connect(("127.0.0.1", game_port)).is_ok());
    let tuned = std::fs::read_to_string(kit.join("server.properties")).unwrap();
    assert!(tuned.contains("view-distance=") && tuned.contains("simulation-distance="), "{tuned}");
    islet(&kit, &["schedule", "0", "0"]);
    islet(&kit, &["stop"]);

    // The same project deployed over SSH with memory left to the host.
    let host_dir = root.path().join("host").join("paper");
    let target = Target {
        host: "127.0.0.1".into(),
        port: ssh_port,
        user: std::env::var("USER").unwrap(),
        auth: "key".into(),
        key_path: Some(ssh.join("client").display().to_string()),
        dir: host_dir.display().to_string(),
        game_port,
        memory_mb: 0,
        ..Target::default()
    };
    runtime.block_on(services.remote_connect(&project.id, target, None, |_| std::future::ready(true))).unwrap();
    services.file_operation(&project.id, FileOperation::DeployServer { options: DeployOptions { accept_eula: true, world: None } }).unwrap();
    println!("deploy: {}", operation(&events, &runtime));
    let status = runtime.block_on(services.remote_status(&project.id)).unwrap();
    assert!(status.state.running && status.state.ready, "{status:?}");
    assert!(status.ping.is_some(), "the server answers at {}", status.address);
    assert!(host_dir.join("plugins").join(&plugin).exists());
    assert!(std::fs::read_to_string(host_dir.join("start.sh")).unwrap().contains("MC_MEMORY=\"${MC_MEMORY:-auto}\""));

    // A plugin removed in the launcher leaves the host on update.
    std::fs::write(host_dir.join("plugins/stale.jar"), b"old").unwrap();
    services.file_operation(&project.id, FileOperation::DeployServer { options: DeployOptions { accept_eula: true, world: None } }).unwrap();
    println!("update: {}", operation(&events, &runtime));
    assert!(!host_dir.join("plugins/stale.jar").exists(), "plugins are replaced, not merged");
    assert!(host_dir.join("plugins").join(&plugin).exists());

    runtime.block_on(services.remote_action(&project.id, "stop")).unwrap();
    islet(&host_dir, &["schedule", "0", "0"]);
    services.remote_forget(&project.id, &services.remote_info(&project.id).unwrap().target.unwrap()).unwrap();
}

#[test]
fn large_loopback_upload_handles_backpressure_and_early_exit() {
    if !cfg!(target_os = "linux") || !Path::new("/usr/sbin/sshd").is_file() {
        return;
    }
    let Ok(user) = std::env::var("USER") else {
        return;
    };
    let root = tempfile::tempdir().unwrap();
    let ssh = root.path().join("ssh");
    std::fs::create_dir_all(&ssh).unwrap();
    let probe_listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let ssh_port = probe_listener.local_addr().unwrap().port();
    drop(probe_listener);
    let _sshd = sshd(&ssh, ssh_port);

    let target = Target {
        host: "127.0.0.1".into(),
        port: ssh_port,
        user,
        fingerprint: Some(russh::keys::load_public_key(ssh.join("host.pub")).unwrap().fingerprint(russh::keys::HashAlg::Sha256).to_string()),
        auth: "key".into(),
        key_path: Some(ssh.join("client").display().to_string()),
        dir: root.path().join("host").display().to_string(),
        ..Target::default()
    };

    // Build a 64 MiB deterministic payload (large enough to exceed the SSH
    // window many times over on loopback and overflow russh's per-channel queue
    // if incoming messages are not drained concurrently).
    let payload_path = root.path().join("payload.bin");
    let total_bytes: u64 = 64 * 1024 * 1024;
    {
        use std::io::Write;
        let mut f = std::fs::File::create(&payload_path).unwrap();
        let block: Vec<u8> = (0..1024 * 1024).map(|i| (i % 251) as u8).collect();
        for _ in 0..64 {
            f.write_all(&block).unwrap();
        }
        f.sync_all().unwrap();
    }

    // Also prepare a 64 MiB gzipped tar archive for a real upload and unpack.
    let archive_src = root.path().join("archive-src");
    let archive_path = root.path().join("archive.tar.gz");
    std::fs::create_dir_all(&archive_src).unwrap();
    std::fs::write(archive_src.join("start.sh"), "#!/bin/sh\n").unwrap();
    std::fs::write(archive_src.join("islet.sh"), "#!/bin/sh\n").unwrap();
    std::fs::hard_link(&payload_path, archive_src.join("blob.bin")).unwrap();
    islet::core::remote::pack(&archive_src, &archive_path, false).unwrap();

    let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
    runtime.block_on(async {
        let session = Session::connect(&target, None).await.unwrap();

        // 1. 64 MiB loopback upload while the remote emits >200 stderr lines
        //    during the transfer. Previously deadlocked russh's session loop.
        let last_progress = std::sync::atomic::AtomicU64::new(0);
        let progress = |sent: u64| {
            last_progress.store(sent, std::sync::atomic::Ordering::Relaxed);
        };
        let noisy_script = "i=0; while [ $i -lt 220 ]; do echo \"warn-$i\" >&2; i=$((i+1)); done; wc -c";
        let output = tokio::time::timeout(
            Duration::from_secs(30),
            session.upload(noisy_script, &payload_path, &progress),
        )
        .await
        .expect("64 MiB loopback upload timed out (backpressure deadlock)")
        .unwrap();
        assert!(output.ok(), "unexpected failure: {output:?}");
        assert_eq!(output.stdout.trim(), total_bytes.to_string());
        assert!(output.stderr.contains("warn-219"), "stderr truncated: {}", output.stderr);
        assert_eq!(last_progress.load(std::sync::atomic::Ordering::Relaxed), total_bytes);

        // 2. A real archive: it arrives and unpacks beside the server's files,
        //    which only the switch afterwards touches.
        let unpack_dir = root.path().join("unpacked");
        let dir = unpack_dir.display().to_string();
        let uploads = || std::fs::read_dir(unpack_dir.join(".islet")).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("deploy-")).count();
        std::fs::create_dir_all(&unpack_dir).unwrap();
        std::fs::write(unpack_dir.join("start.sh"), "old").unwrap();
        let probe = session.run(&islet::core::remote::probe_script(&dir)).await.unwrap();
        let deploy = islet::core::remote::Deploy::new(&dir, &islet::core::remote::parse_probe(&probe.stdout));
        let tar_progress = |_: u64| {};
        let archive_size = std::fs::metadata(&archive_path).unwrap().len();
        let send = async |size: u64| {
            tokio::time::timeout(Duration::from_secs(30), session.upload(&deploy.receive(size), &archive_path, &tar_progress))
                .await
                .expect("archive upload timed out")
                .unwrap()
        };
        // One that isn't the size it should be is refused, and can be cleared.
        assert!(!send(archive_size + 1).await.ok());
        assert_eq!(uploads(), 1);
        assert!(session.run(&deploy.discard()).await.unwrap().ok());
        assert_eq!(uploads(), 0);

        let sent = send(archive_size).await;
        assert!(sent.ok(), "upload failed: {sent:?}");
        let unpacked = session.run(&deploy.unpack()).await.unwrap();
        assert!(unpacked.ok(), "unpack failed: {unpacked:?}");
        assert_eq!(std::fs::read_to_string(unpack_dir.join("start.sh")).unwrap(), "old");
        let begun = session.run(&deploy.begin(false, "true")).await.unwrap();
        assert!(begun.ok(), "{begun:?}");
        let ended = loop {
            let seen = session.run(&deploy.look(false)).await.unwrap();
            let switch = islet::core::remote::parse_switch(&seen.stdout);
            if switch.ended.is_some() {
                break switch;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        };
        assert_eq!(ended.ended, Some(islet::core::remote::Ended::Ok), "{ended:?}");
        assert!(session.run(&deploy.discard()).await.unwrap().ok());
        assert_eq!(std::fs::metadata(unpack_dir.join("blob.bin")).unwrap().len(), total_bytes);
        assert_eq!(std::fs::read_to_string(unpack_dir.join("start.sh")).unwrap(), "#!/bin/sh\n");
        assert_eq!(uploads(), 0);

        // 3. Remote exits early with a non-zero status while the send window is
        //    under heavy pressure: must not hang and must preserve remote stderr.
        let fail_out = tokio::time::timeout(
            Duration::from_secs(20),
            session.upload("head -c 65536 >/dev/null; echo 'disk full' >&2; exit 28", &payload_path, &tar_progress),
        )
        .await
        .expect("early-error upload timed out")
        .unwrap();
        assert_eq!(fail_out.status, Some(28));
        assert!(fail_out.stderr.contains("disk full"), "stderr lost: {:?}", fail_out.stderr);

        // 4. Remote closes early with exit 0 before reading the full upload:
        //    must return an error rather than silently treating a truncated upload as success.
        let truncated = tokio::time::timeout(
            Duration::from_secs(20),
            session.upload("head -c 65536 >/dev/null; exit 0", &payload_path, &tar_progress),
        )
        .await
        .expect("early-close upload timed out");
        assert!(truncated.is_err(), "truncated upload unexpectedly succeeded: {truncated:?}");

        session.close().await;
    });
}
