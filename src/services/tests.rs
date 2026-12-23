use tokio::io::BufReader;

use super::launch::{
    analysis_log_text, build_excerpt, drain_readers, launcher_header, read_lossy_line,
    read_tail_text, resolve_memory_mb,
};
use super::*;
use crate::core::accounts::AccountProvider;
use crate::core::{crash, platform};


fn account(ownership: Option<bool>) -> Account {
    Account {
        id: "microsoft:00000000-0000-0000-0000-000000000001".into(),
        provider: AccountProvider::Microsoft,
        username: "Alex_Builds".into(),
        uuid: "00000000-0000-0000-0000-000000000001".into(),
        xuid: None,
        ownership,
        skin_url: None,
        skin_slim: false,
        created_at: 0,
    }
}

#[tokio::test]
async fn session_requires_verified_ownership_and_keychain_token() {
    let (_root, services, _id) = crash_services();
    let mut settings = services.settings.get();
    settings.client_id = "11111111-1111-4111-8111-111111111111".into();
    services.update_settings(settings).unwrap();

    for unowned in [account(Some(false)), account(None)] {
        let err = services.session_for_account(&unowned).await.unwrap_err();
        assert_eq!(err.code(), "owner_required");
    }

    // A synthetic accounts.json entry with ownership=true but no OS keychain
    // refresh token cannot obtain a launch session.
    let synthetic = account(Some(true));
    let err = services.session_for_account(&synthetic).await.unwrap_err();
    assert!(
        matches!(err.code(), "auth_expired" | "keychain"),
        "expected auth_expired or keychain, got {:?}",
        err
    );
}

#[test]
fn direct_settings_changes_require_launch_approval() {
    use crate::core::{instances::LaunchConfig, launch::approval};

    let (_root, services, id) = crash_services();
    let config = LaunchConfig { post_exit: "example".into(), ..LaunchConfig::default() };
    let mut settings = services.settings.get();
    settings.launch = config.clone();
    assert_eq!(services.update_settings(settings.clone()).unwrap_err().code(), "launch_trust");
    assert_eq!(services.configure_launch(&id, config.clone(), None).unwrap_err().code(), "launch_trust");
    approval::remember(&services.paths, None, &config).unwrap();
    services.update_settings(settings).unwrap();
    assert!(services.configure_launch(&id, config.clone(), None).is_err());
    approval::remember(&services.paths, Some(&id), &config).unwrap();
    services.configure_launch(&id, config, None).unwrap();
}

#[tokio::test]
async fn log_reader_keeps_reading_after_non_utf8_line() {
    // "中文" in GBK, as a Chinese-locale Windows JVM prints it, then CRLF.
    let input: &[u8] = b"first\n\xd6\xd0\xce\xc4\r\nafter\n";
    let mut reader = BufReader::new(input);
    let mut buffer = Vec::new();
    let mut lines = Vec::new();
    while let Some(line) = read_lossy_line(&mut reader, &mut buffer).await {
        lines.push(line);
    }
    assert_eq!(lines.len(), 3);
    assert_eq!(lines[0], "first");
    assert!(!lines[1].ends_with('\r'));
    assert_eq!(lines[2], "after");
}

#[test]
fn instance_memory_overrides_automatic_and_manual_settings() {
    assert_eq!(
        resolve_memory_mb(Some(3072), true, 4096, 16384, 151),
        3072
    );
    assert_eq!(resolve_memory_mb(None, true, 4096, 16384, 0), 4096);
    assert_eq!(resolve_memory_mb(None, false, 4096, 16384, 151), 4096);
    assert_eq!(resolve_memory_mb(None, false, 6144, 16384, 0), 6144);
}

pub(super) fn crash_services() -> (tempfile::TempDir, Arc<AppServices>, String) {
    let root = tempfile::tempdir().unwrap();
    let paths = AppPaths::from_root(root.path()).unwrap();
    let (events, _receiver) = async_channel::unbounded();
    let services = AppServices::new(paths, events).unwrap();
    let instance = services.instances.create("崩溃测试", "1.21", "release").unwrap();
    (root, services, instance.id)
}

#[test]
fn crash_analysis_reads_the_current_launcher_log_and_honours_since() {
    let (_root, services, id) = crash_services();
    let log = services
        .paths
        .instance_logs_dir(&id)
        .join("latest.log");
    std::fs::write(
        &log,
        "java.lang.UnsupportedClassVersionError: example/Main has been compiled by a more recent version of the Java Runtime (class file version 65.0)\n",
    )
    .unwrap();

    let current = services.analyze_crash(&id, 0).unwrap();
    assert_eq!(current.diagnoses[0].title, "需要 Java 21");

    let stale = services
        .analyze_crash(&id, crate::core::util::now_millis() + 60_000)
        .unwrap();
    assert!(stale.diagnoses.is_empty());
    assert!(stale.excerpt.is_empty());
}

#[test]
fn crash_analysis_only_uses_crash_reports_written_after_the_launch() {
    let (_root, services, id) = crash_services();
    let reports = services
        .paths
        .instance_game_dir(&id)
        .join("crash-reports");
    std::fs::create_dir_all(&reports).unwrap();
    std::fs::write(
        reports.join("crash-2026-10-28_12.00.00-client.txt"),
        "---- Minecraft Crash Report ----\nDescription: Initializing game\njava.lang.OutOfMemoryError: Java heap space\n",
    )
    .unwrap();

    let current = services.analyze_crash(&id, 0).unwrap();
    assert_eq!(current.diagnoses[0].title, "内存不足");

    let stale = services
        .analyze_crash(&id, crate::core::util::now_millis() + 60_000)
        .unwrap();
    assert!(stale.diagnoses.is_empty());
}

#[test]
fn crash_analysis_reads_fresh_native_vm_reports() {
    let (_root, services, id) = crash_services();
    let game = services.paths.instance_game_dir(&id);
    std::fs::create_dir_all(&game).unwrap();
    std::fs::write(game.join("hs_err_pid123.log"), "# A fatal error has been detected by the Java Runtime Environment:\n# SIGSEGV\n# Problematic frame:\n# C  [nvoglv64.dll+0x1234]\n").unwrap();
    let analysis = services.analyze_crash(&id, 0).unwrap();
    assert!(!analysis.diagnoses.is_empty());
    assert!(analysis.excerpt.contains("nvoglv64"));
    assert!(services.analyze_crash(&id, crate::core::util::now_millis() + 60_000).unwrap().diagnoses.is_empty());
}

#[test]
fn crash_analysis_reads_only_the_log_tail_and_caps_the_excerpt() {
    let (_root, services, id) = crash_services();
    let log = services
        .paths
        .instance_logs_dir(&id)
        .join("latest.log");
    let mut content = String::from(
        "java.lang.UnsupportedClassVersionError: old/Main (class file version 65.0)\n",
    );
    // Larger than the 512 KiB log window, so the first error must fall
    // outside and cannot be reported again for this launch.
    content.push_str(&"x".repeat(600 * 1024));
    content.push_str("\njava.lang.OutOfMemoryError: Java heap space\n");
    std::fs::write(&log, content).unwrap();

    let analysis = services.analyze_crash(&id, 0).unwrap();
    assert_eq!(analysis.diagnoses.len(), 1);
    assert_eq!(analysis.diagnoses[0].title, "内存不足");
    assert!(analysis.excerpt.lines().count() <= 60);
    assert!(!analysis.excerpt.contains("UnsupportedClassVersionError"));
}

#[test]
fn crash_analysis_picks_the_newest_fresh_crash_report() {
    let (_root, services, id) = crash_services();
    let reports = services
        .paths
        .instance_game_dir(&id)
        .join("crash-reports");
    std::fs::create_dir_all(&reports).unwrap();
    std::fs::write(
        reports.join("crash-older.txt"),
        "Error: Could not find or load main class net.minecraft.client.main.Main\n",
    )
    .unwrap();
    std::thread::sleep(Duration::from_millis(50));
    std::fs::write(
        reports.join("crash-newer.txt"),
        "java.lang.OutOfMemoryError: Java heap space\n",
    )
    .unwrap();

    let analysis = services.analyze_crash(&id, 0).unwrap();
    assert_eq!(analysis.diagnoses.len(), 1);
    assert_eq!(analysis.diagnoses[0].title, "内存不足");
}

#[test]
fn excerpt_prefers_crash_report_header_and_then_log_tail() {
    let report = (0..30)
        .map(|index| format!("report line {index}"))
        .collect::<Vec<_>>()
        .join("\n");
    let log = (0..100)
        .map(|index| format!("log line {index}"))
        .collect::<Vec<_>>()
        .join("\n");
    let excerpt = build_excerpt(&log, Some(&report));
    let lines: Vec<&str> = excerpt.lines().collect();
    assert_eq!(lines.len(), 60);
    assert_eq!(lines[0], "report line 0");
    assert_eq!(lines[19], "report line 19");
    assert_eq!(lines[20], "log line 60");
    assert_eq!(lines[59], "log line 99");
}

#[test]
fn mod_count_ignores_disabled_jars_and_other_files() {
    let root = tempfile::tempdir().unwrap();
    let paths = AppPaths::from_root(root.path()).unwrap();
    let mods = paths
        .instance_game_dir("00000000-0000-0000-0000-000000000000")
        .join("mods");
    std::fs::create_dir_all(&mods).unwrap();
    for name in ["sodium.jar", "lithium.JAR", "iris.jar.disabled", "notes.txt"] {
        std::fs::write(mods.join(name), b"x").unwrap();
    }
    std::fs::create_dir_all(mods.join("folder.jar")).unwrap();
    assert_eq!(
        instance_mod_count(&paths, "00000000-0000-0000-0000-000000000000"),
        2
    );
    assert_eq!(instance_mod_count(&paths, "missing"), 0);
}

#[test]
fn launcher_header_reads_logs_from_before_the_rename() {
    let old = "[MC Launcher] version=1.21 memory=2560MB java=21\n[12:00:00] Booting";
    assert_eq!(launcher_header(old), old.lines().next());
    let new = "[Islet] version=1.21 memory=2560MB java=21\n";
    assert_eq!(launcher_header(new), new.lines().next());
    assert_eq!(launcher_header("[Islet] post-exit: x (exit 0)\n"), None);
}

#[test]
fn crash_analysis_keeps_the_memory_header_outside_the_log_tail() {
    let (_root, services, id) = crash_services();
    let log = services
        .paths
        .instance_logs_dir(&id)
        .join("latest.log");
    let mut content = String::from(
        "[Islet] version=1.21 memory=2560MB java=21.0.2 (21), user=Steve\n",
    );
    // Push the header outside the 512 KiB tail window.
    content.push_str(&"x".repeat(600 * 1024));
    content.push_str("\njava.lang.OutOfMemoryError: Java heap space\n");
    std::fs::write(&log, content).unwrap();

    let (tail, _) = read_tail_text(&log, 512 * 1024).unwrap().unwrap();
    assert!(!tail.contains("memory=2560MB"));

    let (text, _) = analysis_log_text(&log, 512 * 1024).unwrap().unwrap();
    assert!(text.contains("memory=2560MB"));
    assert!(text.contains("Java heap space"));

    let analysis = services.analyze_crash(&id, 0).unwrap();
    assert_eq!(analysis.diagnoses.len(), 1);
    let expected = crash::clamp_memory_mb(4096, platform::total_memory_mb());
    if expected > 2560 {
        assert_eq!(
            analysis.diagnoses[0].fix,
            Some(crate::core::crash::Fix::RaiseMemory { mb: expected })
        );
        assert!(
            analysis.diagnoses[0]
                .detail
                .contains(&format!("{expected} MB"))
        );
    } else {
        assert_eq!(
            analysis.diagnoses[0].fix,
            Some(crate::core::crash::Fix::None)
        );
    }
}

#[tokio::test]
async fn drain_readers_aborts_a_reader_whose_pipe_never_closes() {
    use std::sync::atomic::{AtomicBool, Ordering};

    struct MarkOnDrop(Arc<AtomicBool>);
    impl Drop for MarkOnDrop {
        fn drop(&mut self) {
            self.0.store(true, Ordering::SeqCst);
        }
    }

    let stopped = Arc::new(AtomicBool::new(false));
    let flag = stopped.clone();
    let reader = tokio::spawn(async move {
        let _mark = MarkOnDrop(flag);
        std::future::pending::<()>().await;
    });

    let started = std::time::Instant::now();
    drain_readers(
        vec![reader],
        Duration::from_millis(20),
        Duration::from_secs(1),
    )
    .await;
    assert!(started.elapsed() < Duration::from_secs(2));
    assert!(stopped.load(Ordering::SeqCst));
}

#[tokio::test]
async fn drain_readers_waits_for_a_normal_reader() {
    let (sender, receiver) = tokio::sync::oneshot::channel();
    let reader = tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(20)).await;
        let _ = sender.send(());
    });
    drain_readers(
        vec![reader],
        Duration::from_secs(1),
        Duration::from_secs(1),
    )
    .await;
    assert!(receiver.await.is_ok());
}

/// Two worlds, to see that work on one leaves the other alone.
fn two_worlds() -> (tempfile::TempDir, Arc<AppServices>, String, String) {
    let (root, services, first) = crash_services();
    let second = services.instances.create("另一个世界", "1.21", "release").unwrap().id;
    (root, services, first, second)
}

#[test]
fn work_on_one_world_blocks_only_that_world() {
    let (_root, services, first, second) = two_worlds();
    let busy = services.claim(&first).unwrap();
    assert_eq!(services.ensure_idle(&first).unwrap_err().code(), "instance_busy");
    assert_eq!(services.claim(&first).err().unwrap().code(), "instance_busy");
    let other = services.claim(&second).unwrap();
    // What needs the whole launcher idle still waits for both.
    assert_eq!(services.claim_all(SHARED_FILES).err().unwrap().code(), "busy");
    assert!(services.activity() == Activity::Working);
    drop((busy, other));
    assert!(services.activity() == Activity::Idle);

    // Shared files are used by every world.
    let shared = services.claim_all(SHARED_FILES).unwrap();
    assert!(services.claim(&first).is_err() && services.claim(&second).is_err());
    drop(shared);
    services.claim(&first).unwrap();
}

#[test]
fn a_world_wrapping_up_counts_as_work() {
    let (_root, services, first, second) = two_worlds();
    lock(&services.finishing).insert(first.clone());
    assert!(services.activity() == Activity::Working);
    assert_eq!(services.claim(&first).err().unwrap().code(), "instance_busy");
    // A launch waits by itself instead of being refused.
    services.ensure_free(&first).unwrap();
    services.claim(&second).unwrap();
}

#[tokio::test]
async fn a_launch_waits_for_the_last_game_to_wrap_up() {
    let (_root, services, first, _second) = two_worlds();
    let cancel = CancellationToken::new();
    services.wait_until_finished(&first, &cancel).await.unwrap();

    lock(&services.finishing).insert(first.clone());
    let waiting = tokio::spawn({
        let (services, first, cancel) = (services.clone(), first.clone(), cancel.clone());
        async move { services.wait_until_finished(&first, &cancel).await }
    });
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(!waiting.is_finished());
    lock(&services.finishing).remove(&first);
    services.finished.notify_waiters();
    tokio::time::timeout(Duration::from_secs(5), waiting).await.unwrap().unwrap().unwrap();

    // Cancelling ends the wait without waiting for the backup.
    lock(&services.finishing).insert(first.clone());
    cancel.cancel();
    let error = services.wait_until_finished(&first, &cancel).await.unwrap_err();
    assert_eq!(error.code(), "cancelled");
}

#[tokio::test]
async fn stopping_a_launch_being_prepared_cancels_it() {
    let (_root, services, first, second) = two_worlds();
    let launch = CancellationToken::new();
    lock(&services.starting).insert(first.clone(), launch.clone());
    assert_eq!(services.ensure_free(&first).unwrap_err().code(), "instance_busy");
    assert_eq!(services.stop_instance(&second, false).unwrap_err().code(), "not_running");
    assert!(!launch.is_cancelled());
    services.stop_instance(&first, false).unwrap();
    assert!(launch.is_cancelled());
}

#[test]
fn an_operation_frees_its_world_before_the_page_hears_of_it() {
    let root = tempfile::tempdir().unwrap();
    let (events, receiver) = async_channel::unbounded();
    let services = AppServices::new(AppPaths::from_root(root.path()).unwrap(), events).unwrap();
    let id = services.instances.create("世界", "1.21", "release").unwrap().id;
    let busy = services.claim(&id).unwrap();
    let (task, cancel) = services.new_task();
    services.cancel_task(&task);
    assert!(cancel.is_cancelled());
    services.finish_operation(busy, Some(&task), Err(crate::core::download::cancelled_error()));
    services.claim(&id).unwrap();
    assert!(lock(&services.tasks).is_empty());
    let told = std::iter::from_fn(|| receiver.try_recv().ok()).any(|event| matches!(event, UiEvent::OperationComplete { key, task: Some(ended), result: Err(error) } if key == id && ended == task && error.code == "cancelled"));
    assert!(told);
}

#[tokio::test]
async fn a_reserved_launch_keeps_its_world_and_can_be_cancelled_before_it_starts() {
    let (_root, services, first, second) = two_worlds();
    let ticket = services.reserve_launch(&first).unwrap();
    assert_eq!(services.reserve_launch(&first).err().unwrap().code(), "instance_busy");
    assert_eq!(services.delete_instance(&first).unwrap_err().code(), "instance_busy");
    assert_eq!(services.claim(&first).err().unwrap().code(), "instance_busy");
    assert_eq!(services.running_work().starting, std::slice::from_ref(&first));
    services.claim(&second).unwrap();
    // As when the player cancels while the launch commands are being approved.
    services.stop_instance(&first, false).unwrap();
    assert_eq!(ticket.start(None, None).unwrap_err().code(), "cancelled");
    services.claim(&first).unwrap();
    // One that is given up without starting frees the world too.
    drop(services.reserve_launch(&first).unwrap());
    services.delete_instance(&first).unwrap();
}

#[test]
fn a_new_world_is_busy_before_anything_else_can_use_it() {
    let (_root, services, _first, _second) = two_worlds();
    let (made, busy) = services.create_busy("新的", "1.21", "release").unwrap();
    assert_eq!(services.claim(&made.id).err().unwrap().code(), "instance_busy");
    drop(busy);
    services.claim(&made.id).unwrap();
}

#[test]
fn data_that_has_moved_is_not_written_any_more() {
    let (_root, services, first, _second) = two_worlds();
    services.moved.store(true, Ordering::SeqCst);
    let settings = services.settings.get();
    for result in [services.claim(&first).map(|_| ()), services.update_settings(settings).map(|_| ()), services.delete_instance(&first).map(|_| ()), services.reserve_launch(&first).map(|_| ())] {
        assert_eq!(result.unwrap_err().code(), "storage");
    }
}

#[test]
fn the_page_can_ask_for_the_work_it_shows() {
    let (_root, services, first, second) = two_worlds();
    let before = services.snapshot().revision;
    let quiet = services.claim(&second).unwrap();
    let busy = services.claim(&first).unwrap();
    let (task, _cancel) = services.new_task();
    services.show(&busy, Some(&task));
    // Only what ends with an event: the page would show the rest for good.
    assert_eq!(services.running_work().operations, HashMap::from([(first.clone(), Some(task))]));
    drop((busy, quiet));
    assert!(services.running_work().operations.is_empty());
    assert!(services.snapshot().revision > before);
}

#[test]
fn what_an_old_request_learned_is_not_kept_after_the_account_is_gone() {
    let (_root, services, _first, _second) = two_worlds();
    let account = account(Some(true));
    services.accounts.upsert(account.clone()).unwrap();
    let seen = services.credentials_of(&account.id);
    services.with_credentials(&account.id, seen, || Ok(())).unwrap();
    // Signed in again meanwhile, then removed.
    *lock(&services.credentials).entry(account.id.clone()).or_default() += 1;
    let now = services.credentials_of(&account.id);
    let write = |seen| services.with_credentials(&account.id, seen, || Ok(())).map_err(|error| error.code());
    assert_eq!(write(seen), Err("account_changed"));
    write(now).unwrap();
    services.accounts.remove(&account.id).unwrap();
    assert_eq!(write(now), Err("account_changed"));
}

#[test]
fn a_launch_given_up_before_it_began_is_told_to_a_page_loaded_since() {
    let root = tempfile::tempdir().unwrap();
    let (events, receiver) = async_channel::unbounded();
    let services = AppServices::new(AppPaths::from_root(root.path()).unwrap(), events).unwrap();
    let id = services.instances.create("世界", "1.21", "release").unwrap().id;
    drop(services.reserve_launch(&id).unwrap());
    // Free by the time the page hears of it.
    services.claim(&id).unwrap();
    let told = std::iter::from_fn(|| receiver.try_recv().ok()).filter(|event| matches!(event, UiEvent::LaunchDropped { instance_id } if *instance_id == id)).count();
    assert_eq!(told, 1);
}

#[test]
fn a_sign_in_keeps_the_data_in_place_until_it_ended() {
    let root = tempfile::tempdir().unwrap();
    let (events, receiver) = async_channel::unbounded();
    let services = AppServices::new(AppPaths::from_root(root.path()).unwrap(), events).unwrap();
    let cancel = CancellationToken::new();
    lock(&services.logins).insert("l".into(), Login { cancel: cancel.clone(), started: None });
    let started = LoginStartData { login_id: "l".into(), mode: "device".into(), authorize_url: None, user_code: Some("ABCD".into()), verification_uri: None, expires_in: None };
    services.login_started(started);
    let shown = services.running_work().logins;
    assert_eq!(shown[0].started.as_ref().unwrap().user_code.as_deref(), Some("ABCD"));
    // It may just be writing the account, so cancelling only asks.
    services.cancel_login("l");
    assert!(cancel.is_cancelled() && services.running_work().logins.is_empty());
    assert_eq!(services.claim_all(STORAGE_MIGRATION).err().unwrap().code(), "busy");
    services.finish_login_result("l", Ok(account(Some(true))));
    assert!(std::iter::from_fn(|| receiver.try_recv().ok()).any(|event| matches!(event, UiEvent::LoginComplete { .. })));
    // While data moves, neither a sign-in nor a new world starts.
    let _moving = services.claim_all(STORAGE_MIGRATION).unwrap();
    assert_eq!(services.set_active_account(None).unwrap_err().code(), "storage");
    assert_eq!(services.create_instance("新的", "1.21", "release").unwrap_err().code(), "storage");
    assert_eq!(services.create_server_project("新的", "1.21", "paper").unwrap_err().code(), "storage");
    assert_eq!(services.remove_account("x").unwrap_err().code(), "storage");
}

/// A wrapper that ends at once; the game comes a second later, by way of
/// another program, and crashes.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn a_world_stays_in_use_until_a_game_that_came_late_ends() {
    use crate::core::process::Wrapped;
    let dir = tempfile::tempdir().unwrap();
    let java = dir.path().join("java");
    std::os::unix::fs::symlink("/bin/sh", &java).unwrap();
    let start = |script: &str| {
        let mark = Wrapped::mark();
        let mut command = tokio::process::Command::new("/bin/sh");
        command.arg("-c").arg(script).arg(&java).arg(&mark).current_dir(dir.path());
        Wrapped::start(&mut command, &java, mark).unwrap()
    };
    let (mut child, game) = start("sh -c 'sleep 1; exec \"$0\" -c \"sleep 1; echo x > ended; :\" \"$1\"' \"$0\" \"$1\" & exit 0");
    child.wait().await.unwrap();
    assert!(super::launch::outlive_wrapper(Arc::new(game), true).await);
    assert!(dir.path().join("ended").exists());

    // One that failed left nothing to wait for but a helper of its own, which
    // is no game.
    let (mut child, game) = start("sh -c 'sleep 1; :' \"$1\" & exit 1");
    child.wait().await.unwrap();
    let ended = std::time::Instant::now();
    assert!(!super::launch::outlive_wrapper(Arc::new(game), false).await);
    assert!(ended.elapsed() < Duration::from_secs(5));

    // Stopped while nothing of it is to be seen: it is ended when it comes.
    let (mut child, game) = start("exit 0");
    let wrapper = child.id().unwrap();
    child.wait().await.unwrap();
    let mark = game.mark_for_tests();
    let game = Arc::new(game);
    let waiting = tokio::spawn(super::launch::outlive_wrapper(game.clone(), true));
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert!(game.to_stop(wrapper).is_empty() && !waiting.is_finished());
    let mut late = tokio::process::Command::new(&java).arg("-c").arg("while :; do sleep 0.1; done").arg(&mark).spawn().unwrap();
    late.wait().await.unwrap();
    assert!(tokio::time::timeout(Duration::from_secs(5), waiting).await.unwrap().unwrap());
}

#[test]
fn a_crash_is_known_by_its_report_when_no_code_tells() {
    let (_root, services, id) = crash_services();
    let now = crate::core::util::now_millis();
    let dir = services.paths.instance_game_dir(&id);
    let _ = std::fs::remove_dir_all(dir.join("crash-reports"));
    assert!(!services.crashed_since(&id, now));
    std::fs::create_dir_all(dir.join("crash-reports")).unwrap();
    std::fs::write(dir.join("crash-reports/crash-x-client.txt"), "x").unwrap();
    assert!(services.crashed_since(&id, now));
    assert!(!services.crashed_since(&id, now + 60_000));
}
