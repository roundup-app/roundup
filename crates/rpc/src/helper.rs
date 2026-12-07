//! HL8977: the helpers roundup starts, each recorded with the processes that need it, and ended
//! when the last of them ends.

use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use rustix::process::{Pid, Signal, kill_process, test_kill_process};

const GRACE: Duration = Duration::from_secs(2);

/// A directory of one record per helper: its pid, then the pid of each process that needs it.
pub struct Registry {
    dir: PathBuf,
}

impl Registry {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    /// The folder beside the Daemon socket (`crate::socket_path`), so a test or sandbox socket
    /// has its own registry and the Daemons and App on one socket share one.
    pub fn shared() -> io::Result<Self> {
        let mut dir = crate::socket_path()?.into_os_string();
        dir.push(".helpers");
        Ok(Self::new(dir))
    }

    /// HL8977a: `user` needs the helper named `key`. A live helper of that name gains `user` and
    /// `spawn` does not run; otherwise `spawn` starts it and returns its pid.
    pub fn start(
        &self,
        key: &str,
        user: u32,
        spawn: impl FnOnce() -> io::Result<u32>,
    ) -> io::Result<u32> {
        if let Some((helper, mut users)) = self.read(key).filter(|(helper, _)| alive(*helper)) {
            if !users.contains(&user) {
                users.push(user);
                self.write(key, helper, &users)?;
            }
            return Ok(helper);
        }
        let helper = spawn()?;
        self.write(key, helper, &[user])?;
        Ok(helper)
    }

    /// PH19: ends the live helper named `key` when none of its users is alive, TERM then KILL
    /// after 2 s, and forgets it, so the next `start` spawns its own. A helper with a live user
    /// is left alone.
    pub fn end_orphan(&self, key: &str) {
        let Some((helper, users)) = self.read(key) else {
            return;
        };
        if users.iter().any(|user| alive(*user)) {
            return;
        }
        if alive(helper) {
            signal(helper, Signal::TERM);
            let until = std::time::Instant::now() + GRACE;
            while alive(helper) && std::time::Instant::now() < until {
                std::thread::sleep(Duration::from_millis(20));
            }
            if alive(helper) {
                signal(helper, Signal::KILL);
            }
        }
        drop(std::fs::remove_file(self.dir.join(key)));
    }

    /// HL8977b: ends each helper none of whose users is alive, TERM then KILL after 2 s, and
    /// passes `log` one `info` line with the count. Returns the count.
    pub fn sweep(&self, log: impl FnOnce(&str)) -> usize {
        let Ok(entries) = std::fs::read_dir(&self.dir) else {
            return 0;
        };
        let mut ended = Vec::new();
        for path in entries.flatten().map(|entry| entry.path()) {
            let Some((helper, users)) = read_file(&path) else {
                continue;
            };
            if users.iter().any(|user| alive(*user)) {
                continue;
            }
            if alive(helper) {
                ended.push(helper);
                signal(helper, Signal::TERM);
            }
            drop(std::fs::remove_file(&path));
        }
        if !ended.is_empty() {
            std::thread::sleep(GRACE);
        }
        for pid in ended.iter().filter(|pid| alive(**pid)) {
            signal(*pid, Signal::KILL);
        }
        if !ended.is_empty() {
            log(&format!(
                "info: ended {} helper(s) with no user",
                ended.len()
            ));
        }
        ended.len()
    }

    fn read(&self, key: &str) -> Option<(u32, Vec<u32>)> {
        read_file(&self.dir.join(key))
    }

    fn write(&self, key: &str, helper: u32, users: &[u32]) -> io::Result<()> {
        std::fs::create_dir_all(&self.dir)?;
        let mut text = helper.to_string();
        for user in users {
            text.push_str(&format!("\n{user}"));
        }
        std::fs::write(self.dir.join(key), text)
    }
}

fn read_file(path: &Path) -> Option<(u32, Vec<u32>)> {
    let text = std::fs::read_to_string(path).ok()?;
    let mut pids = text.lines().filter_map(|line| line.parse().ok());
    Some((pids.next()?, pids.collect()))
}

fn signal(pid: u32, signal: Signal) {
    if let Some(pid) = i32::try_from(pid).ok().and_then(Pid::from_raw) {
        kill_process(pid, signal).ok();
    }
}

/// Running, and not a zombie awaiting its parent's `wait`.
fn alive(pid: u32) -> bool {
    let Some(raw) = i32::try_from(pid).ok().and_then(Pid::from_raw) else {
        return false;
    };
    if test_kill_process(raw).is_err() {
        return false;
    }
    !std::fs::read_to_string(format!("/proc/{pid}/stat"))
        .map(|stat| {
            stat.rsplit(')')
                .next()
                .is_some_and(|rest| rest.trim_start().starts_with('Z'))
        })
        .unwrap_or_else(|_| zombie_by_ps(pid))
}

fn zombie_by_ps(pid: u32) -> bool {
    Command::new("ps")
        .args(["-o", "stat=", "-p", &pid.to_string()])
        .stderr(Stdio::null())
        .output()
        .map(|out| String::from_utf8_lossy(&out.stdout).trim().starts_with('Z'))
        .unwrap_or(false)
}
