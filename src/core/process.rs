//! The player's own shell commands. They can start other programs, which
//! must not go on writing to a world once the launcher says they stopped.
use std::path::{Path, PathBuf};
use std::process::Output;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use tokio::process::{Child, Command};
use tokio_util::sync::CancellationToken;

/// How a command ended.
#[derive(Debug)]
pub enum Ended {
    Finished(Output),
    TimedOut,
    Cancelled,
}

/// How long ended programs get to disappear.
const GONE: Duration = Duration::from_secs(5);

/// Runs `command` and waits for it, at most `limit` and until `cancel`. In
/// those two cases everything it started is ended first, and an error means
/// some of it could not be.
pub async fn run(mut command: Command, limit: Duration, cancel: &CancellationToken) -> std::io::Result<Ended> {
    if cancel.is_cancelled() {
        return Ok(Ended::Cancelled);
    }
    command.stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).kill_on_drop(true);
    let (child, tree) = Tree::start(&mut command)?;
    let output = child.wait_with_output();
    tokio::pin!(output);
    let ended = tokio::select! {
        biased;
        () = cancel.cancelled() => Ended::Cancelled,
        output = &mut output => return output.map(Ended::Finished),
        () = tokio::time::sleep(limit) => Ended::TimedOut,
    };
    tree.kill();
    // Also collects the command itself, which counts as running until then.
    let _ = tokio::time::timeout(GONE, &mut output).await;
    let asked = std::time::Instant::now();
    while tree.running() {
        if asked.elapsed() > GONE {
            return Err(std::io::Error::other("a program the command started is still running"));
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    Ok(ended)
}

/// A command and the programs it started: a process group of its own.
#[cfg(unix)]
struct Tree(i32);

#[cfg(unix)]
impl Tree {
    fn start(command: &mut Command) -> std::io::Result<(Child, Self)> {
        use std::os::unix::process::CommandExt;
        command.as_std_mut().process_group(0);
        let child = command.spawn()?;
        let group = child.id().and_then(|id| i32::try_from(id).ok()).filter(|id| *id > 1);
        Ok((child, Self(group.ok_or_else(|| std::io::Error::other("the command has no process id"))?)))
    }

    fn signal(&self, signal: i32) -> bool {
        // SAFETY: a plain system call; the group is the one made for the command.
        unsafe { libc::kill(-self.0, signal) == 0 }
    }

    fn kill(&self) {
        self.signal(libc::SIGKILL);
    }

    fn running(&self) -> bool {
        self.signal(0)
    }
}

/// A command and the programs it started: a job object.
#[cfg(windows)]
struct Tree(std::os::windows::io::OwnedHandle);

#[cfg(windows)]
impl Tree {
    /// The command joins the job before its first instruction, or a program
    /// it starts at once would not be part of it.
    fn start(command: &mut Command) -> std::io::Result<(Child, Self)> {
        use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
        use windows_sys::Win32::System::JobObjects::{AssignProcessToJobObject, CreateJobObjectW};
        use windows_sys::Win32::System::Threading::{CREATE_NO_WINDOW, CREATE_SUSPENDED};

        // SAFETY: both pointers may be null; the new handle is owned below.
        let job = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
        if job.is_null() {
            return Err(std::io::Error::last_os_error());
        }
        // SAFETY: `job` was just created and nothing else closes it.
        let job = unsafe { OwnedHandle::from_raw_handle(job as _) };
        command.creation_flags(CREATE_NO_WINDOW | CREATE_SUSPENDED);
        let mut child = command.spawn()?;
        let joined = match (child.raw_handle(), child.id()) {
            // SAFETY: both handles are open.
            (Some(process), Some(id)) => match unsafe { AssignProcessToJobObject(job.as_raw_handle() as _, process as _) } {
                0 => Err(std::io::Error::last_os_error()),
                _ => resume(id),
            },
            _ => Err(std::io::Error::other("the command has no process id")),
        };
        if let Err(error) = joined {
            // It has not run anything yet, so ending it is enough.
            let _ = child.start_kill();
            return Err(error);
        }
        Ok((child, Self(job)))
    }

    fn kill(&self) {
        use std::os::windows::io::AsRawHandle;
        // SAFETY: the handle is open.
        unsafe { windows_sys::Win32::System::JobObjects::TerminateJobObject(self.0.as_raw_handle() as _, 1) };
    }

    fn running(&self) -> bool {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::System::JobObjects::{JOBOBJECT_BASIC_ACCOUNTING_INFORMATION, JobObjectBasicAccountingInformation, QueryInformationJobObject};

        // SAFETY: plain numbers, for which zero is valid.
        let mut info: JOBOBJECT_BASIC_ACCOUNTING_INFORMATION = unsafe { std::mem::zeroed() };
        let size = std::mem::size_of::<JOBOBJECT_BASIC_ACCOUNTING_INFORMATION>() as u32;
        // SAFETY: `info` is live and `size` bytes long.
        let read = unsafe { QueryInformationJobObject(self.0.as_raw_handle() as _, JobObjectBasicAccountingInformation, (&raw mut info).cast(), size, std::ptr::null_mut()) };
        read == 0 || info.ActiveProcesses > 0
    }

    /// The programs in the job, with their file names.
    fn programs(&self) -> std::io::Result<Vec<(u32, String)>> {
        use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
        use windows_sys::Win32::System::Diagnostics::ToolHelp::{PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS};
        use windows_sys::Win32::System::JobObjects::IsProcessInJob;
        use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};

        let snapshot = snapshot(TH32CS_SNAPPROCESS)?;
        let mut found = Vec::new();
        // SAFETY: plain numbers and text, for which zero is valid.
        let mut entry: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        // SAFETY: the snapshot is open and `entry` says how long it is.
        let mut more = unsafe { Process32FirstW(snapshot.as_raw_handle() as _, &mut entry) };
        if more == 0 {
            return Err(std::io::Error::last_os_error());
        }
        while more != 0 {
            // SAFETY: a plain system call; the handle is owned below.
            let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, entry.th32ProcessID) };
            // Those of other users can't be opened, and aren't in the job.
            if !process.is_null() {
                // SAFETY: `process` was just opened and nothing else closes it.
                let process = unsafe { OwnedHandle::from_raw_handle(process as _) };
                let mut inside = 0;
                // SAFETY: both handles are open and `inside` is live.
                let read = unsafe { IsProcessInJob(process.as_raw_handle() as _, self.0.as_raw_handle() as _, &mut inside) };
                if read != 0 && inside != 0 {
                    let end = entry.szExeFile.iter().position(|c| *c == 0).unwrap_or(entry.szExeFile.len());
                    found.push((entry.th32ProcessID, String::from_utf16_lossy(&entry.szExeFile[..end])));
                }
            }
            // SAFETY: as above.
            more = unsafe { Process32NextW(snapshot.as_raw_handle() as _, &mut entry) };
        }
        Ok(found)
    }
}

#[cfg(windows)]
fn snapshot(of: u32) -> std::io::Result<std::os::windows::io::OwnedHandle> {
    use std::os::windows::io::{FromRawHandle, OwnedHandle};
    use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
    use windows_sys::Win32::System::Diagnostics::ToolHelp::CreateToolhelp32Snapshot;

    // SAFETY: a plain system call; the handle is owned below.
    let snapshot = unsafe { CreateToolhelp32Snapshot(of, 0) };
    if snapshot == INVALID_HANDLE_VALUE {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: `snapshot` was just created and nothing else closes it.
    Ok(unsafe { OwnedHandle::from_raw_handle(snapshot as _) })
}

/// Lets a process that was started suspended run.
#[cfg(windows)]
fn resume(process: u32) -> std::io::Result<()> {
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next};
    use windows_sys::Win32::System::Threading::{OpenThread, ResumeThread, THREAD_SUSPEND_RESUME};

    let snapshot = snapshot(TH32CS_SNAPTHREAD)?;
    // SAFETY: plain numbers, for which zero is valid.
    let mut entry: THREADENTRY32 = unsafe { std::mem::zeroed() };
    entry.dwSize = std::mem::size_of::<THREADENTRY32>() as u32;
    let mut resumed = false;
    // SAFETY: the snapshot is open and `entry` says how long it is.
    let mut more = unsafe { Thread32First(snapshot.as_raw_handle() as _, &mut entry) };
    while more != 0 {
        if entry.th32OwnerProcessID == process {
            // SAFETY: a plain system call; the handle is owned below.
            let thread = unsafe { OpenThread(THREAD_SUSPEND_RESUME, 0, entry.th32ThreadID) };
            if thread.is_null() {
                return Err(std::io::Error::last_os_error());
            }
            // SAFETY: `thread` was just opened and nothing else closes it.
            let thread = unsafe { OwnedHandle::from_raw_handle(thread as _) };
            // SAFETY: the handle is open.
            if unsafe { ResumeThread(thread.as_raw_handle() as _) } == u32::MAX {
                return Err(std::io::Error::last_os_error());
            }
            resumed = true;
        }
        // SAFETY: as above.
        more = unsafe { Thread32Next(snapshot.as_raw_handle() as _, &mut entry) };
    }
    if resumed { Ok(()) } else { Err(std::io::Error::other("the command has no thread")) }
}

/// A game started through the player's wrapper command. The wrapper need not
/// be the process that is the game, may take the game down with it when asked
/// to end, and may end before the game does, or even before it starts.
pub struct Wrapped {
    java: PathBuf,
    /// Among the arguments of what the wrapper runs, and of nothing else.
    #[cfg(unix)]
    mark: String,
    #[cfg(windows)]
    tree: Tree,
    seen: AtomicBool,
    stopping: AtomicBool,
    killing: AtomicBool,
    ended: AtomicBool,
}

/// What still runs of a launch.
#[derive(Debug, Default, PartialEq)]
pub struct Left {
    /// The processes that are the game itself.
    pub games: Vec<u32>,
    /// Programs between the wrapper and the game, which may still start it.
    pub others: Vec<u32>,
}

impl Left {
    pub fn is_empty(&self) -> bool {
        self.games.is_empty() && self.others.is_empty()
    }
}

impl Wrapped {
    /// An argument for Java that tells this launch from every other program,
    /// also from one that works on the same folder.
    pub fn mark() -> String {
        format!("-Dislet.launch={}", uuid::Uuid::new_v4().simple())
    }

    /// `command` has to pass `mark` on to Java.
    pub fn start(command: &mut Command, java: &Path, mark: String) -> std::io::Result<(Child, Self)> {
        #[cfg(unix)]
        let child = command.spawn()?;
        #[cfg(windows)]
        let (child, tree) = Tree::start(command)?;
        #[cfg(windows)]
        let _ = mark;
        let game = Self {
            java: java.to_path_buf(),
            #[cfg(unix)]
            mark,
            #[cfg(windows)]
            tree,
            seen: AtomicBool::new(false),
            stopping: AtomicBool::new(false),
            killing: AtomicBool::new(false),
            ended: AtomicBool::new(false),
        };
        Ok((child, game))
    }

    #[cfg(all(test, target_os = "linux"))]
    pub(crate) fn mark_for_tests(&self) -> String {
        self.mark.clone()
    }

    fn is_java(&self, program: &str) -> bool {
        let name = Path::new(program).file_name();
        name.is_some_and(|name| self.java.file_name().is_some_and(|java| java.eq_ignore_ascii_case(name)))
    }

    /// What runs of this launch now. An error says nothing about that.
    pub fn left(&self) -> std::io::Result<Left> {
        let mut left = self.find()?;
        if !left.games.is_empty() {
            self.seen.store(true, Ordering::SeqCst);
        }
        // On Windows the others are all that was ever started: once there was
        // a game, that is what it opened, such as a browser.
        if cfg!(windows) && self.seen() {
            left.others.clear();
        }
        Ok(left)
    }

    #[cfg(windows)]
    fn find(&self) -> std::io::Result<Left> {
        let (games, others): (Vec<_>, Vec<_>) = self.tree.programs()?.into_iter().partition(|(_, name)| self.is_java(name));
        let ids = |programs: Vec<(u32, String)>| programs.into_iter().map(|(id, _)| id).collect();
        Ok(Left { games: ids(games), others: ids(others) })
    }

    #[cfg(target_os = "linux")]
    fn find(&self) -> std::io::Result<Left> {
        let mut left = Left::default();
        for entry in std::fs::read_dir("/proc")? {
            let Some(id) = entry?.file_name().to_str().and_then(|name| name.parse::<u32>().ok()) else { continue };
            // Gone meanwhile, or empty as it waits to be collected.
            let Ok(line) = std::fs::read(format!("/proc/{id}/cmdline")) else { continue };
            let line = String::from_utf8_lossy(&line);
            if line.contains(&self.mark) {
                if self.is_java(line.split('\0').next().unwrap_or_default()) { left.games.push(id) } else { left.others.push(id) }
            }
        }
        Ok(left)
    }

    #[cfg(all(unix, not(target_os = "linux")))]
    fn find(&self) -> std::io::Result<Left> {
        let output = std::process::Command::new("/bin/ps").args(["-axww", "-o", "pid=,command="]).output()?;
        if !output.status.success() {
            return Err(std::io::Error::other(String::from_utf8_lossy(&output.stderr).into_owned()));
        }
        let java = self.java.display().to_string();
        let mut left = Left::default();
        for line in String::from_utf8_lossy(&output.stdout).lines() {
            let Some((id, command)) = line.trim_start().split_once(' ') else { continue };
            let (Ok(id), command) = (id.parse::<u32>(), command.trim_start()) else { continue };
            if command.contains(&self.mark) {
                // The path may have spaces in it; a wrapper may use the name only.
                let game = command.starts_with(&java) || self.is_java(command.split(' ').next().unwrap_or_default());
                if game { left.games.push(id) } else { left.others.push(id) }
            }
        }
        Ok(left)
    }

    /// The wrapper's own process is gone, and its id may be another's soon.
    pub fn wrapper_ended(&self) {
        self.ended.store(true, Ordering::SeqCst);
    }

    /// There has been a game.
    pub fn seen(&self) -> bool {
        self.seen.load(Ordering::SeqCst)
    }

    /// What to end to stop the game: the game itself, so that it can save;
    /// what should start it only as long as there is no game.
    pub fn to_stop(&self, wrapper: u32) -> Vec<u32> {
        self.stopping.store(true, Ordering::SeqCst);
        let left = self.left().unwrap_or_default();
        if left.games.is_empty() { self.with_wrapper(left.others, wrapper) } else { left.games }
    }

    /// The same without waiting for a save: all of it.
    pub fn to_kill(&self, wrapper: u32) -> Vec<u32> {
        self.stopping.store(true, Ordering::SeqCst);
        self.killing.store(true, Ordering::SeqCst);
        let Left { mut games, others } = self.left().unwrap_or_default();
        games.extend(others);
        self.with_wrapper(games, wrapper)
    }

    fn with_wrapper(&self, mut ids: Vec<u32>, wrapper: u32) -> Vec<u32> {
        if !self.ended.load(Ordering::SeqCst) && !ids.contains(&wrapper) {
            ids.push(wrapper);
        }
        ids
    }

    pub fn stopping(&self) -> bool {
        self.stopping.load(Ordering::SeqCst)
    }

    pub fn killing(&self) -> bool {
        self.killing.load(Ordering::SeqCst)
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    fn sh(script: &str) -> Command {
        let mut command = Command::new("/bin/sh");
        command.arg("-c").arg(script);
        command
    }

    #[tokio::test]
    async fn a_command_that_ends_by_itself_gives_its_output() {
        let ended = run(sh("echo out; echo err >&2; exit 3"), Duration::from_secs(20), &CancellationToken::new()).await.unwrap();
        let Ended::Finished(output) = ended else { panic!("{ended:?}") };
        assert_eq!((output.status.code(), output.stdout.as_slice(), output.stderr.as_slice()), (Some(3), b"out\n".as_slice(), b"err\n".as_slice()));
    }

    #[tokio::test]
    async fn a_cancelled_command_never_starts() {
        let dir = tempfile::tempdir().unwrap();
        let cancel = CancellationToken::new();
        cancel.cancel();
        let ended = run(sh(&format!("echo x > '{}'", dir.path().join("ran").display())), Duration::from_secs(20), &cancel).await.unwrap();
        assert!(matches!(ended, Ended::Cancelled));
        assert!(!dir.path().join("ran").exists());
    }

    /// A game that is a shell under the name of Java, for a wrapper that is
    /// `script` with Java as `$0` and the mark as `$1`.
    #[cfg(target_os = "linux")]
    fn wrapped(dir: &Path, script: &str) -> (Child, Wrapped) {
        let java = dir.join("java");
        std::os::unix::fs::symlink("/bin/sh", &java).unwrap();
        let mark = Wrapped::mark();
        let mut command = Command::new("/bin/sh");
        command.arg("-c").arg(script).arg(&java).arg(&mark);
        Wrapped::start(&mut command, &java, mark).unwrap()
    }

    #[cfg(target_os = "linux")]
    fn end(id: u32) {
        // SAFETY: a plain system call, for a process that a test started.
        unsafe { libc::kill(id as i32, libc::SIGKILL) };
    }

    /// The wrapper ends at once and leaves the game running.
    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn a_game_is_found_after_its_wrapper_ended() {
        let dir = tempfile::tempdir().unwrap();
        let (mut child, game) = wrapped(dir.path(), "\"$0\" -c 'while :; do sleep 0.1; done' \"$1\" & exit 0");
        let wrapper = child.id().unwrap();
        child.wait().await.unwrap();
        game.wrapper_ended();
        // Another Java program that works on the same folder.
        let mut other = std::process::Command::new(dir.path().join("java")).args(["-c", "while :; do sleep 0.1; done"]).arg(dir.path()).spawn().unwrap();
        tokio::time::sleep(Duration::from_millis(300)).await;
        let games = game.to_stop(wrapper);
        assert!(games.len() == 1 && games[0] != wrapper && games[0] != other.id() && game.stopping(), "{games:?}");
        end(games[0]);
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert!(game.to_kill(wrapper).is_empty(), "nothing is left, and the wrapper's id isn't used again");
        other.kill().unwrap();
        other.wait().unwrap();
    }

    /// The wrapper hands over to a program that starts the game later.
    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn what_will_start_the_game_counts_until_it_has() {
        let dir = tempfile::tempdir().unwrap();
        let (mut child, game) = wrapped(dir.path(), "sh -c 'sleep 2; exec \"$0\" -c \"while :; do sleep 0.1; done\" \"$1\"' \"$0\" \"$1\" & exit 0");
        child.wait().await.unwrap();
        game.wrapper_ended();
        // A program that is just being replaced shows no arguments for a moment.
        let until = async |ready: fn(&Left) -> bool| {
            for _ in 0..200 {
                let left = game.left().unwrap();
                if ready(&left) {
                    return left;
                }
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            panic!("{:?}", game.left());
        };
        let left = until(|left| left.others.len() == 1).await;
        assert!(left.games.is_empty() && !game.seen(), "{left:?}");
        let later = until(|left| !left.games.is_empty()).await;
        assert!(later.games == left.others && later.others.is_empty() && game.seen(), "{later:?}");
        end(later.games[0]);
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert!(game.left().unwrap().is_empty());
    }

    #[tokio::test]
    async fn cancelling_ends_what_the_command_started() {
        let dir = tempfile::tempdir().unwrap();
        let ticks = dir.path().join("ticks");
        // The writer is a child of the shell and holds none of its pipes.
        let script = format!("sh -c 'while :; do echo x >> \"{}\"; sleep 0.05; done' >/dev/null 2>&1; echo never", ticks.display());
        for cancelled in [true, false] {
            let _ = std::fs::remove_file(&ticks);
            let cancel = CancellationToken::new();
            let stop = async {
                while !ticks.exists() {
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
                if cancelled {
                    cancel.cancel();
                }
            };
            let limit = Duration::from_secs(if cancelled { 60 } else { 1 });
            let (ended, ()) = tokio::join!(run(sh(&script), limit, &cancel), stop);
            assert!(matches!((ended.unwrap(), cancelled), (Ended::Cancelled, true) | (Ended::TimedOut, false)));
            let size = std::fs::metadata(&ticks).unwrap().len();
            tokio::time::sleep(Duration::from_millis(300)).await;
            assert_eq!(std::fs::metadata(&ticks).unwrap().len(), size, "nothing writes any more");
        }
    }
}
