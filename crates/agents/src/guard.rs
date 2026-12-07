//! AMG1–AMG4, AMG6, AMG8: the memory guard. A process is an Agent's when its environment holds
//! `ROUNDUP_AGENT` and this Daemon's own `RUPD_SOCKET`; when the Agents' processes together pass the budget, or the Mac's memory
//! pressure runs critical, the largest of them is ended with SIGKILL. A stopped process keeps its
//! memory, so nothing is stopped, and nothing is resumed or rerun afterwards. AMG8: a helper an
//! Agent's tools left behind is ended at any size.

use std::collections::{HashMap, HashSet};
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::time::Duration;

use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

/// The environment variable the launch command sets to the Agent's id.
const MARK: &str = "ROUNDUP_AGENT=";
/// The environment variable Agent programs inherit from the Daemon that started them (AMG6).
const SOCKET: &str = "RUPD_SOCKET=";
/// The `kern.memorystatus_vm_pressure_level` at which the Mac's memory is critical.
const CRITICAL: u8 = 4;
/// Time between two readings of the process list.
const TICK: Duration = Duration::from_secs(1);
/// AMG8: a helper younger than this may still be starting.
const HELPER_AGE: u64 = 60;

/// One process as the guard reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reading {
    pub pid: u32,
    /// The Agent whose marker the process carries, or `None` for an unmarked process.
    pub agent: Option<String>,
    pub memory: u64,
    pub name: String,
    /// An Agent's own `claude` or the Daemon: never ended.
    pub protected: bool,
}

/// Why a process was ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    Budget,
    Critical,
}

/// A process the guard ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct End {
    pub agent: String,
    pub name: String,
    pub memory: u64,
    pub reason: Reason,
}

impl End {
    /// The note the Agent and its Door get: the process, its memory, the reason and the fix.
    pub fn note(&self) -> String {
        const GB: u64 = 1 << 30;
        let size = if self.memory >= GB {
            format!("{} GB", self.memory / GB)
        } else {
            format!("{} MB", self.memory >> 20)
        };
        let reason = match self.reason {
            Reason::Budget => "Agents used over half of this Mac's memory",
            Reason::Critical => "this Mac's memory ran critical",
        };
        format!(
            "roundup ended {} ({size}): {reason}; run fewer at once",
            self.name
        )
    }
}

/// What one reading of the machine returns.
pub struct Sample {
    pub readings: Vec<Reading>,
    pub ram: u64,
    pub level: u8,
    /// AMG8: the leftover helpers to end, whatever their size.
    pub helpers: Vec<u32>,
}

/// The machine, as the sampler reads and acts on it.
pub trait Source: Send + 'static {
    fn sample(&mut self) -> Sample;
    fn end(&mut self, pid: u32);
}

/// AMG2: the pids to end. Only Agents' processes count and only they can be returned, never a
/// `claude`. Over `budget` it returns the largest first until the rest is at or under it; at
/// critical `level` with nothing over it, the largest alone.
pub fn decide(readings: &[Reading], budget: u64, level: u8) -> Vec<u32> {
    let mut big: Vec<&Reading> = readings
        .iter()
        .filter(|r| r.agent.is_some() && !r.protected)
        .collect();
    big.sort_by(|a, b| b.memory.cmp(&a.memory).then(a.pid.cmp(&b.pid)));
    let mut sum: u64 = big.iter().map(|r| r.memory).sum();
    let mut ends = Vec::new();
    for r in &big {
        if sum <= budget {
            break;
        }
        sum -= r.memory;
        ends.push(r.pid);
    }
    if ends.is_empty() && level >= CRITICAL {
        ends.extend(big.first().map(|r| r.pid));
    }
    ends
}

/// AMG1: each process's marker, read from its environment once per pid and start time.
pub struct Marks {
    /// AMG6: this Daemon's socket; only a process holding it is this Daemon's Agent's.
    socket: OsString,
    seen: HashMap<(u32, u64), Owner>,
}

/// Whose a process is, by its environment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Owner {
    /// An Agent of this Daemon, by id.
    Own(String),
    /// Marked with another Daemon's `RUPD_SOCKET`.
    Other,
    Nobody,
}

impl Marks {
    pub fn new(socket: impl Into<OsString>) -> Self {
        Self {
            socket: socket.into(),
            seen: HashMap::new(),
        }
    }

    /// The Agent marking `pid`; `read` fetches its environment and runs only the first time.
    pub fn agent(
        &mut self,
        pid: u32,
        start: u64,
        read: impl FnOnce() -> Vec<OsString>,
    ) -> Option<String> {
        match self.owner(pid, start, read) {
            Owner::Own(agent) => Some(agent),
            _ => None,
        }
    }

    /// AMG8: like `agent`, and tells another Daemon's process from an unmarked one.
    pub fn owner(&mut self, pid: u32, start: u64, read: impl FnOnce() -> Vec<OsString>) -> Owner {
        self.seen
            .entry((pid, start))
            .or_insert_with(|| {
                let environ = read();
                match marker(&environ, &self.socket) {
                    Some(agent) => Owner::Own(agent),
                    None if holds_other_socket(&environ, &self.socket) => Owner::Other,
                    None => Owner::Nobody,
                }
            })
            .clone()
    }

    /// Forget processes that no longer run.
    fn keep(&mut self, live: &HashSet<(u32, u64)>) {
        self.seen.retain(|key, _| live.contains(key));
    }
}

/// AMG6: the Agent id in an environment of `KEY=value` entries, when the environment also holds
/// `socket`, the Daemon's own `RUPD_SOCKET`. Another Daemon's socket, or none, marks nothing.
pub fn marker(environ: &[OsString], socket: &OsStr) -> Option<String> {
    let value = |key: &str| {
        environ
            .iter()
            .find_map(|entry| entry.to_str()?.strip_prefix(key))
    };
    (value(SOCKET)? == socket.to_str()?)
        .then(|| value(MARK).map(str::to_owned))
        .flatten()
}

fn holds_other_socket(environ: &[OsString], socket: &OsStr) -> bool {
    environ
        .iter()
        .filter_map(|entry| entry.to_str()?.strip_prefix(SOCKET))
        .any(|value| Some(value) != socket.to_str())
        && environ
            .iter()
            .any(|entry| entry.to_str().is_some_and(|e| e.starts_with(MARK)))
}

/// One process of the machine's list, before any marker is read.
pub struct Proc {
    pub pid: u32,
    pub parent: Option<u32>,
    pub start: u64,
    pub name: String,
    pub memory: u64,
    /// The program the process runs, when the machine says.
    pub exe: Option<PathBuf>,
    /// The command line's arguments after the program.
    pub args: Vec<String>,
    /// Seconds the process has run.
    pub age: u64,
}

/// AMG8: the pids of leftover helpers among `procs`: parent pid 1, run over a minute, and a
/// `herdr-core --hc-launchd` server, a `dns-sd` or a Chrome for Testing. `owner` is asked only for
/// those; one marked with another Daemon's socket is that Daemon's.
pub fn leftover_helpers(
    procs: &[Proc],
    own: u32,
    mut owner: impl FnMut(&Proc) -> Owner,
) -> Vec<u32> {
    procs
        .iter()
        .filter(|p| p.pid != own && p.parent == Some(1) && p.age > HELPER_AGE)
        .filter(|p| is_helper(p) && owner(p) != Owner::Other)
        .map(|p| p.pid)
        .collect()
}

fn is_helper(p: &Proc) -> bool {
    let exe = p.exe.as_deref().map(|e| e.to_string_lossy());
    (p.name == "herdr-core" && p.args.iter().any(|a| a == "--hc-launchd"))
        || p.name == "dns-sd"
        || exe.is_some_and(|e| {
            e.contains("Google Chrome for Testing") || e.contains("chrome-for-testing")
        })
}

/// AMG5: the Agents' processes among `procs`. A Daemon an Agent started inherits the Agent's
/// marker, so `own` and every process descended from it is unmarked, whatever its environment.
/// AMG6: a process running `claude_exe`, the program the Daemon launches, is never ended, whatever
/// its name (Claude Code runs as `versions/<version>`).
pub fn read(
    procs: &[Proc],
    own: u32,
    claudes: &HashSet<u32>,
    claude_exe: Option<&Path>,
    mut mark: impl FnMut(&Proc) -> Option<String>,
) -> Vec<Reading> {
    let parents: HashMap<u32, Option<u32>> = procs.iter().map(|p| (p.pid, p.parent)).collect();
    let in_daemon = |mut pid: u32| {
        // The step bound keeps a cyclic parent table from looping.
        for _ in 0..parents.len() {
            if pid == own {
                return true;
            }
            match parents.get(&pid) {
                Some(Some(parent)) => pid = *parent,
                _ => return false,
            }
        }
        false
    };
    procs
        .iter()
        .filter(|p| !in_daemon(p.pid))
        .filter_map(|p| {
            let agent = mark(p)?;
            Some(Reading {
                pid: p.pid,
                agent: Some(agent),
                memory: p.memory,
                protected: claudes.contains(&p.pid)
                    || p.name == "claude"
                    || claude_exe.is_some_and(|exe| p.exe.as_deref() == Some(exe)),
                name: p.name.clone(),
            })
        })
        .collect()
}

/// The process table as the guard walks it: one pid at a time, never the whole list.
pub trait Table {
    /// The pids whose parent is `pid`.
    fn children(&mut self, pid: u32) -> Vec<u32>;
    /// The process `pid`, `None` when it is gone.
    fn proc(&mut self, pid: u32) -> Option<Proc>;
}

/// IC8900b: the processes of the trees under `roots`, each read once. Nothing outside a tree is
/// asked for.
pub fn trees(table: &mut impl Table, roots: &HashSet<u32>) -> Vec<Proc> {
    let mut seen: HashSet<u32> = HashSet::new();
    let mut todo: Vec<u32> = roots.iter().copied().collect();
    todo.sort_unstable();
    let mut found = Vec::new();
    while let Some(pid) = todo.pop() {
        if !seen.insert(pid) {
            continue;
        }
        todo.extend(table.children(pid));
        found.extend(table.proc(pid));
    }
    found
}

/// The real machine: `sysinfo` for processes and environments, `pidrusage` for macOS footprints.
pub struct Live {
    system: System,
    marks: Marks,
    /// AMG6: the canonical path of the program the Daemon launches as Claude Code.
    claude_exe: Option<PathBuf>,
    /// The pids of the Agents' `claude` programs, asked afresh at each reading.
    claudes: Box<dyn Fn() -> HashSet<u32> + Send>,
    /// AMG1: the pids a reading marked, kept as roots so one that reparents to init after its
    /// parent exits stays the Agent's.
    marked: HashSet<u32>,
}

impl Live {
    /// `socket` is this Daemon's `RUPD_SOCKET`; `claude_exe` the program it launches as Claude Code.
    pub fn new(
        socket: impl Into<OsString>,
        claude_exe: Option<PathBuf>,
        claudes: impl Fn() -> HashSet<u32> + Send + 'static,
    ) -> Self {
        Self {
            system: System::new(),
            marks: Marks::new(socket),
            claude_exe,
            claudes: Box::new(claudes),
            marked: HashSet::new(),
        }
    }
}

impl Table for Live {
    fn children(&mut self, pid: u32) -> Vec<u32> {
        children_of(pid)
    }

    fn proc(&mut self, pid: u32) -> Option<Proc> {
        let id = Pid::from_u32(pid);
        self.system.refresh_processes_specifics(
            ProcessesToUpdate::Some(&[id]),
            true,
            ProcessRefreshKind::nothing()
                .with_memory()
                .with_exe(UpdateKind::OnlyIfNotSet)
                .with_cmd(UpdateKind::OnlyIfNotSet),
        );
        let p = self.system.process(id)?;
        // Linux lists each thread as a process sharing its process's RSS; counting them
        // would charge one Agent's memory once per thread.
        if p.thread_kind().is_some() {
            return None;
        }
        Some(Proc {
            pid,
            parent: p.parent().map(Pid::as_u32),
            start: p.start_time(),
            name: p.name().to_string_lossy().into_owned(),
            memory: p.memory(),
            exe: p.exe().map(Path::to_path_buf),
            args: p
                .cmd()
                .iter()
                .skip(1)
                .map(|a| a.to_string_lossy().into_owned())
                .collect(),
            age: p.run_time(),
        })
    }
}

#[cfg(target_vendor = "apple")]
fn children_of(pid: u32) -> Vec<u32> {
    use libproc::processes::{ProcFilter, pids_by_type};
    pids_by_type(ProcFilter::ByParentProcess { ppid: pid }).unwrap_or_default()
}

#[cfg(not(target_vendor = "apple"))]
fn children_of(pid: u32) -> Vec<u32> {
    std::fs::read_to_string(format!("/proc/{pid}/task/{pid}/children"))
        .map(|text| {
            text.split_whitespace()
                .filter_map(|w| w.parse().ok())
                .collect()
        })
        .unwrap_or_default()
}

impl Source for Live {
    fn sample(&mut self) -> Sample {
        self.system.refresh_memory();
        let claudes = (self.claudes)();
        let own = std::process::id();
        let roots: HashSet<u32> = claudes.union(&self.marked).copied().collect();
        let found = trees(self, &roots);
        let live: HashSet<(u32, u64)> = found.iter().map(|p| (p.pid, p.start)).collect();
        let marks = &mut self.marks;
        let system = &mut self.system;
        let mut environ = |p: &Proc| {
            let pid = Pid::from_u32(p.pid);
            system.refresh_processes_specifics(
                ProcessesToUpdate::Some(&[pid]),
                false,
                ProcessRefreshKind::nothing().with_environ(UpdateKind::Always),
            );
            system
                .process(pid)
                .map(|p| p.environ().to_vec())
                .unwrap_or_default()
        };
        let helpers = leftover_helpers(&found, own, |p| marks.owner(p.pid, p.start, || environ(p)));
        let mut readings = read(&found, own, &claudes, self.claude_exe.as_deref(), |p| {
            marks.agent(p.pid, p.start, || environ(p))
        });
        for r in &mut readings {
            if let Some(f) = footprint(r.pid) {
                r.memory = f;
            }
        }
        self.marked = readings.iter().map(|r| r.pid).collect();
        self.marks.keep(&live);
        Sample {
            readings,
            ram: self.system.total_memory(),
            level: pressure(),
            helpers,
        }
    }

    fn end(&mut self, pid: u32) {
        use rustix::process::{Pid, Signal, kill_process};
        if let Some(pid) = i32::try_from(pid).ok().and_then(Pid::from_raw) {
            let _ = kill_process(pid, Signal::KILL);
        }
    }
}

/// macOS's `phys_footprint`, the figure Activity Monitor shows; elsewhere `None`, so the RSS read
/// from `/proc` stands.
#[cfg(target_vendor = "apple")]
fn footprint(pid: u32) -> Option<u64> {
    use libproc::pid_rusage::{RUsageInfoV2, pidrusage};
    let usage = pidrusage::<RUsageInfoV2>(i32::try_from(pid).ok()?).ok()?;
    Some(usage.ri_phys_footprint)
}

#[cfg(not(target_vendor = "apple"))]
fn footprint(_pid: u32) -> Option<u64> {
    None
}

/// `kern.memorystatus_vm_pressure_level`: 1 normal, 2 warning, 4 critical. Linux reads 1.
#[cfg(target_vendor = "apple")]
fn pressure() -> u8 {
    use sysctl::Sysctl;
    sysctl::Ctl::new("kern.memorystatus_vm_pressure_level")
        .and_then(|ctl| ctl.value())
        .ok()
        .and_then(|value| match value {
            sysctl::CtlValue::Int(level) => u8::try_from(level).ok(),
            _ => None,
        })
        .unwrap_or(1)
}

#[cfg(not(target_vendor = "apple"))]
fn pressure() -> u8 {
    1
}

/// Lock the Daemon's pages in memory so the sampler runs while the Mac thrashes. macOS has no
/// `mlockall`, and a refusal for a low lock limit is no harm: the sampler then runs unlocked.
#[cfg(target_os = "linux")]
fn lock_memory() {
    use nix::sys::mman::{MlockAllFlags, mlockall};
    let _ = mlockall(MlockAllFlags::MCL_CURRENT);
}

#[cfg(not(target_os = "linux"))]
fn lock_memory() {}

/// A tick that waits one second and never stops.
pub fn every_second() -> impl FnMut() -> bool + Send + 'static {
    || {
        std::thread::sleep(TICK);
        true
    }
}

/// ISE8838e: how the sampler sleeps while no Agent has a program, holding no timer. A start calls
/// `wake`; the flag keeps a wake that lands before `wait` from being lost.
#[derive(Clone, Default)]
pub struct Park(std::sync::Arc<(std::sync::Mutex<bool>, std::sync::Condvar)>);

impl Park {
    pub fn wake(&self) {
        let (woken, signal) = &*self.0;
        *woken.lock().unwrap_or_else(|e| e.into_inner()) = true;
        signal.notify_all();
    }

    fn wait(&self) {
        let (woken, signal) = &*self.0;
        let mut woken = woken.lock().unwrap_or_else(|e| e.into_inner());
        while !*woken {
            woken = signal.wait(woken).unwrap_or_else(|e| e.into_inner());
        }
        *woken = false;
    }
}

/// `tick`, but only once `has_program` holds: with none, the thread parks until `park` wakes it.
pub fn parked_without_program(
    park: Park,
    has_program: impl Fn() -> bool + Send + 'static,
    mut tick: impl FnMut() -> bool + Send + 'static,
) -> impl FnMut() -> bool + Send + 'static {
    move || {
        while !has_program() {
            park.wait();
        }
        tick()
    }
}

/// AMG4: the sampler on its own thread. Per tick it reads once, decides, ends with SIGKILL and
/// reports each end to `told`; it stops when `tick` returns false. `budget` is the sum Agents may
/// hold, half the machine's RAM when `None`. `lock` pins the Daemon's memory first.
pub fn spawn(
    mut source: impl Source,
    budget: Option<u64>,
    lock: bool,
    mut tick: impl FnMut() -> bool + Send + 'static,
    mut told: impl FnMut(End) + Send + 'static,
) -> std::io::Result<std::thread::JoinHandle<()>> {
    std::thread::Builder::new()
        .name("memory-guard".into())
        .spawn(move || {
            if lock {
                lock_memory();
            }
            while tick() {
                let sample = source.sample();
                let budget = budget.unwrap_or(sample.ram / 2);
                let over = sample
                    .readings
                    .iter()
                    .filter(|r| r.agent.is_some() && !r.protected)
                    .map(|r| r.memory)
                    .sum::<u64>()
                    > budget;
                for pid in sample.helpers {
                    source.end(pid);
                }
                for pid in decide(&sample.readings, budget, sample.level) {
                    if let Some(r) = sample.readings.iter().find(|r| r.pid == pid) {
                        // Told first, so the run names the guard before its program exits.
                        told(End {
                            agent: r.agent.clone().unwrap_or_default(),
                            name: r.name.clone(),
                            memory: r.memory,
                            reason: if over {
                                Reason::Budget
                            } else {
                                Reason::Critical
                            },
                        });
                    }
                    source.end(pid);
                }
            }
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    const SOCK: &str = "/d/own.sock";

    const GB: u64 = 1 << 30;

    fn reading(pid: u32, agent: Option<&str>, memory: u64, name: &str) -> Reading {
        Reading {
            pid,
            agent: agent.map(str::to_owned),
            memory,
            name: name.into(),
            protected: name == "claude",
        }
    }

    /// The shape of the 2026-11-07 panic logs: `n` `python3.13` processes of 1 to 22 GB, more than
    /// twice the budget in all, with an Agent's `claude` and a user's Chrome far larger than any.
    fn panic_log(n: u32) -> Vec<Reading> {
        let mut all: Vec<Reading> = (0..n)
            .map(|i| {
                let gb = 1 + u64::from(i * 7919 % 22);
                reading(1000 + i, Some("45"), gb * GB, "python3.13")
            })
            .collect();
        all.push(reading(1, Some("45"), 40 * GB, "claude"));
        all.push(reading(2, None, 50 * GB, "Google Chrome"));
        all
    }

    #[test]
    fn amg2_replays_the_panic_logs_at_64_gb() {
        for n in [87, 28] {
            let readings = panic_log(n);
            let budget = 32 * GB;
            let sum = |ends: &[u32]| -> u64 {
                readings
                    .iter()
                    .filter(|r| r.agent.is_some() && r.name != "claude" && !ends.contains(&r.pid))
                    .map(|r| r.memory)
                    .sum()
            };
            assert!(sum(&[]) > budget, "{n} processes pass the budget");
            let ends = decide(&readings, budget, 1);
            assert!(
                !ends.contains(&1) && !ends.contains(&2),
                "claude or unmarked ended"
            );
            let sizes: Vec<u64> = ends
                .iter()
                .map(|pid| readings.iter().find(|r| r.pid == *pid).unwrap().memory)
                .collect();
            assert!(sizes.windows(2).all(|w| w[0] >= w[1]), "largest first");
            assert!(sum(&ends) <= budget);
            let last = sizes.last().unwrap();
            assert!(sum(&ends) + last > budget, "no more ended than needed");
        }
    }

    #[test]
    fn amg2_critical_pressure_ends_the_largest_under_budget() {
        let readings = [
            reading(10, Some("1"), 2 * GB, "node"),
            reading(11, Some("1"), 3 * GB, "python3"),
            reading(12, Some("1"), 90 * GB, "claude"),
        ];
        assert_eq!(decide(&readings, 32 * GB, 4), vec![11]);
        assert!(decide(&readings, 32 * GB, 2).is_empty());
    }

    #[test]
    fn amg2_budget_boundary_ends_nothing() {
        let readings = [
            reading(10, Some("1"), 16 * GB, "a"),
            reading(11, Some("2"), 16 * GB, "b"),
        ];
        assert!(decide(&readings, 32 * GB, 1).is_empty());
        assert_eq!(decide(&readings, 32 * GB - 1, 1), vec![10]);
    }

    #[test]
    fn amg1_environment_is_read_once_per_pid_and_start_time() {
        let env = |agent: &str| {
            vec![
                OsString::from("A=b"),
                OsString::from(format!("{MARK}{agent}")),
                OsString::from(format!("{SOCKET}{SOCK}")),
            ]
        };
        let mut marks = Marks::new(SOCK);
        let mut reads = 0;
        for _ in 0..3 {
            let got = marks.agent(7, 100, || {
                reads += 1;
                env("45")
            });
            assert_eq!(got.as_deref(), Some("45"));
        }
        assert_eq!(reads, 1);
        assert_eq!(
            marks
                .agent(7, 200, || {
                    reads += 1;
                    env("46")
                })
                .as_deref(),
            Some("46")
        );
        assert_eq!(reads, 2);
        assert_eq!(
            marker(
                &[
                    OsString::from("ROUNDUP_AGENT_ID=3"),
                    OsString::from(format!("{SOCKET}{SOCK}"))
                ],
                OsStr::new(SOCK)
            ),
            None
        );
    }

    #[test]
    fn amg5_a_daemon_started_by_an_agent_and_its_children_are_unmarked() {
        let proc = |pid, parent, name: &str, memory| Proc {
            pid,
            parent: Some(parent),
            start: 1,
            name: name.into(),
            memory,
            exe: None,
            args: vec![],
            age: 0,
        };
        let procs = vec![
            proc(10, 1, "daemon", GB),
            proc(11, 10, "rup", 40 * GB),
            proc(12, 11, "helper", 40 * GB),
            proc(20, 1, "python3", 40 * GB),
        ];
        let got = read(&procs, 10, &HashSet::new(), None, |_| Some("N".into()));
        assert_eq!(got.iter().map(|r| r.pid).collect::<Vec<_>>(), vec![20]);
        assert_eq!(got[0].agent.as_deref(), Some("N"));
        assert_eq!(decide(&got, 32 * GB, 1), vec![20]);
    }

    #[test]
    fn amg6_another_daemons_agent_is_unmarked() {
        let claude = PathBuf::from("/home/u/.local/share/claude/versions/2.1.323");
        let proc = |pid, name: &str, exe: Option<&PathBuf>| Proc {
            pid,
            parent: Some(1),
            start: 1,
            name: name.into(),
            memory: 40 * GB,
            exe: exe.cloned(),
            args: vec![],
            age: 0,
        };
        let procs = vec![
            proc(20, "python3", None),
            proc(21, "python3", None),
            proc(22, "python3", None),
            proc(23, "2.1.323", Some(&claude)),
        ];
        let env = |pid: u32| match pid {
            20 | 23 => vec![format!("{MARK}N"), format!("{SOCKET}{SOCK}")],
            21 => vec![format!("{MARK}N"), format!("{SOCKET}/d/other.sock")],
            _ => vec![format!("{MARK}N")],
        };
        let mut marks = Marks::new(SOCK);
        let got = read(&procs, 10, &HashSet::new(), Some(&claude), |p| {
            marks.agent(p.pid, p.start, || {
                env(p.pid).into_iter().map(OsString::from).collect()
            })
        });
        assert_eq!(got.iter().map(|r| r.pid).collect::<Vec<_>>(), vec![20, 23]);
        assert_eq!(decide(&got, 1, 1), vec![20]);
    }

    #[test]
    fn amg8_leftover_helpers_are_ended_and_nothing_else() {
        let hour10 = 10 * 3600;
        let proc = |pid, parent, name: &str, exe: &str, args: &[&str], age| Proc {
            pid,
            parent: Some(parent),
            start: 1,
            name: name.into(),
            memory: 0,
            exe: Some(PathBuf::from(exe)),
            args: args.iter().map(|a| a.to_string()).collect(),
            age,
        };
        let chrome = "/x/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing";
        let herdr = |pid, parent, args: &[&str], age| {
            proc(pid, parent, "herdr-core", "/b/herdr-core", args, age)
        };
        let procs = vec![
            herdr(10, 1, &["--hc-launchd"], hour10),
            proc(11, 1, "dns-sd", "/usr/bin/dns-sd", &[], hour10),
            proc(12, 1, "Google Chrome for Testing", chrome, &[], hour10),
            herdr(20, 99, &["--hc-launchd"], hour10),
            proc(21, 99, "dns-sd", "/usr/bin/dns-sd", &[], hour10),
            proc(22, 99, "Google Chrome for Testing", chrome, &[], hour10),
            herdr(30, 1, &["--other"], hour10),
            proc(
                31,
                1,
                "Google Chrome",
                "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
                &[],
                hour10,
            ),
            proc(32, 1, "dns-sd", "/usr/bin/dns-sd", &[], 30),
            proc(33, 1, "dns-sd", "/usr/bin/dns-sd", &[], hour10),
            herdr(34, 1, &["--hc-launchd"], 60),
        ];
        let got = leftover_helpers(&procs, 1000, |p| {
            if p.pid == 33 {
                Owner::Other
            } else {
                Owner::Nobody
            }
        });
        assert_eq!(got, vec![10, 11, 12]);
        let other = [
            OsString::from("ROUNDUP_AGENT=1"),
            OsString::from("RUPD_SOCKET=/d/other.sock"),
        ];
        assert!(holds_other_socket(&other, OsStr::new(SOCK)));
        assert!(!holds_other_socket(&other, OsStr::new("/d/other.sock")));
    }

    struct Counting(Arc<Mutex<(usize, Vec<std::thread::ThreadId>)>>);

    impl Source for Counting {
        fn sample(&mut self) -> Sample {
            let mut seen = self.0.lock().unwrap();
            seen.0 += 1;
            seen.1.push(std::thread::current().id());
            Sample {
                readings: vec![],
                ram: 64 * GB,
                level: 1,
                helpers: vec![],
            }
        }
        fn end(&mut self, _: u32) {}
    }

    #[test]
    fn amg4_sampler_reads_once_a_second_on_its_own_thread() {
        let seen = Arc::new(Mutex::new((0, vec![])));
        let mut ticks = 0;
        spawn(
            Counting(Arc::clone(&seen)),
            None,
            false,
            move || {
                ticks += 1;
                ticks <= 3
            },
            drop,
        )
        .unwrap()
        .join()
        .unwrap();
        let seen = seen.lock().unwrap();
        assert_eq!(seen.0, 3, "one reading per tick");
        assert!(seen.1.iter().all(|id| *id != std::thread::current().id()));
    }

    #[test]
    fn ic8900a_an_idle_daemon_reads_no_process() {
        let readings = Arc::new(Mutex::new(0));
        let present = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let park = Park::default();
        let mut ticks = 0;
        let tick = parked_without_program(
            park.clone(),
            {
                let present = Arc::clone(&present);
                move || present.load(std::sync::atomic::Ordering::SeqCst)
            },
            move || {
                ticks += 1;
                ticks <= 1
            },
        );
        struct Count(Arc<Mutex<usize>>);
        impl Source for Count {
            fn sample(&mut self) -> Sample {
                *self.0.lock().unwrap() += 1;
                Sample {
                    readings: vec![],
                    ram: 64 * GB,
                    level: 1,
                    helpers: vec![],
                }
            }
            fn end(&mut self, _: u32) {}
        }
        spawn(Count(Arc::clone(&readings)), None, false, tick, drop).unwrap();
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(*readings.lock().unwrap(), 0, "no Agent program, no reading");
        present.store(true, std::sync::atomic::Ordering::SeqCst);
        park.wake();
        let start = std::time::Instant::now();
        while *readings.lock().unwrap() == 0 {
            assert!(
                start.elapsed() < Duration::from_secs(5),
                "a start wakes a reading"
            );
            std::thread::yield_now();
        }
    }

    /// A table of parents that records each pid asked.
    struct Fake {
        parents: Vec<(u32, u32)>,
        asked: Vec<u32>,
        read: Vec<u32>,
    }

    impl Table for Fake {
        fn children(&mut self, pid: u32) -> Vec<u32> {
            self.asked.push(pid);
            self.parents
                .iter()
                .filter(|(_, p)| *p == pid)
                .map(|(c, _)| *c)
                .collect()
        }
        fn proc(&mut self, pid: u32) -> Option<Proc> {
            self.read.push(pid);
            Some(Proc {
                pid,
                parent: None,
                start: 1,
                name: "p".into(),
                memory: 1,
                exe: None,
                args: vec![],
                age: 0,
            })
        }
    }

    #[test]
    fn ic8900b_the_guard_reads_only_the_agents_trees() {
        let mut table = Fake {
            parents: vec![(11, 10), (12, 11), (21, 20), (31, 30), (99, 1)],
            asked: vec![],
            read: vec![],
        };
        let found = trees(&mut table, &HashSet::from([10, 20]));
        let mut read = table.read.clone();
        read.sort_unstable();
        assert_eq!(read, vec![10, 11, 12, 20, 21], "each tree process once");
        let mut asked = table.asked.clone();
        asked.sort_unstable();
        assert_eq!(asked, read, "children asked only of tree pids");
        assert_eq!(found.len(), 5);
    }
}
