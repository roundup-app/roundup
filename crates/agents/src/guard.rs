//! AMG1–AMG4, AMG6: the memory guard. A process is an Agent's when its environment holds
//! `ROUNDUP_AGENT` and one of this Daemon's own `RUPD_SOCKET`s; when the Agents' processes together pass the budget, or the Mac's memory
//! pressure runs critical, the largest of them is ended with SIGKILL. A stopped process keeps its
//! memory, so nothing is stopped, and nothing is resumed or rerun afterwards.
//! AMG8: the same reading ends every process left by an Agent that has ended.

use std::collections::{HashMap, HashSet};
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

/// The environment variable the launch command sets to the Agent's id.
const MARK: &str = "ROUNDUP_AGENT=";
/// The environment variable Agent programs inherit from the Daemon that started them (AMG6).
const SOCKET: &str = "RUPD_SOCKET=";
/// The `kern.memorystatus_vm_pressure_level` at which the Mac's memory is critical.
const CRITICAL: u8 = 4;
/// Time between two readings of the process list.
const TICK: Duration = Duration::from_secs(1);
/// AMG8: how long a process of an ended Agent has between SIGTERM and SIGKILL.
const GRACE: Duration = Duration::from_secs(2);

/// One process as the guard reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reading {
    pub pid: u32,
    /// With `pid`, names the process even after its pid is reused.
    pub start: u64,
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
    /// AMG8: the Agents whose run is live, read after `readings`.
    pub live: HashSet<String>,
}

/// How a process is ended: `Term` sends SIGTERM, which it may catch; `Force` sends SIGKILL.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kill {
    Term,
    Force,
}

/// The machine, as the sampler reads and acts on it.
pub trait Source: Send + 'static {
    fn sample(&mut self) -> Sample;
    fn end(&mut self, pid: u32, kill: Kill);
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

/// What a process's environment says of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mark {
    /// It holds this Agent's marker and one of this Daemon's sockets.
    Agent(String),
    /// It holds no marker of this Daemon's.
    Other,
    /// The system shows no environment: macOS hides the environment of its own programs, such as
    /// `/bin/sh` and `/bin/sleep`.
    Hidden,
}

/// AMG1: each process's marker, read from its environment once per pid and start time.
pub struct Marks {
    /// AMG6: this Daemon's sockets; only a process holding one is this Daemon's Agent's.
    sockets: Vec<OsString>,
    seen: HashMap<(u32, u64), Mark>,
}

impl Marks {
    pub fn new(sockets: Vec<OsString>) -> Self {
        Self {
            sockets,
            seen: HashMap::new(),
        }
    }

    /// The mark of `pid`; `read` fetches its environment and runs only the first time.
    pub fn mark(&mut self, pid: u32, start: u64, read: impl FnOnce() -> Vec<OsString>) -> Mark {
        self.seen
            .entry((pid, start))
            .or_insert_with(|| marker(&read(), &self.sockets))
            .clone()
    }

    /// Forget processes that no longer run.
    fn keep(&mut self, live: &HashSet<(u32, u64)>) {
        self.seen.retain(|key, _| live.contains(key));
    }
}

/// AMG6: the Agent id in an environment of `KEY=value` entries, when the environment also holds
/// one of `sockets`, the Daemon's own `RUPD_SOCKET`s. Another Daemon's socket, or none, marks
/// nothing; an empty environment is hidden.
pub fn marker(environ: &[OsString], sockets: &[OsString]) -> Mark {
    if environ.is_empty() {
        return Mark::Hidden;
    }
    let value = |key: &str| {
        environ
            .iter()
            .find_map(|entry| entry.to_str()?.strip_prefix(key))
    };
    value(SOCKET)
        .filter(|socket| sockets.iter().any(|own| own == OsStr::new(socket)))
        .and(value(MARK))
        .map_or(Mark::Other, |agent| Mark::Agent(agent.to_owned()))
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
}

/// AMG5: the Agents' processes among `procs`. A Daemon an Agent started inherits the Agent's
/// marker, so `own` and every process descended from it is unmarked, whatever its environment.
/// AMG6: a process running `claude_exe`, the program the Daemon launches, is never ended, whatever
/// its name (Claude Code runs as `versions/<version>`).
/// AMG8: a hidden process is an Agent's when it is the parent, or a hidden parent's parent, of
/// that Agent's process, and its own line of hidden parents ends at the init process or at that
/// Agent's process.
pub fn read(
    procs: &[Proc],
    own: u32,
    claudes: &HashSet<u32>,
    claude_exe: Option<&Path>,
    mut mark: impl FnMut(&Proc) -> Mark,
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
    let marks: HashMap<u32, Mark> = procs
        .iter()
        .filter(|p| !in_daemon(p.pid))
        .map(|p| (p.pid, mark(p)))
        .collect();
    let mut owner: HashMap<u32, &str> = marks
        .iter()
        .filter_map(|(pid, m)| match m {
            Mark::Agent(agent) => Some((*pid, agent.as_str())),
            Mark::Other | Mark::Hidden => None,
        })
        .collect();
    let marked: Vec<(u32, &str)> = owner.iter().map(|(pid, a)| (*pid, *a)).collect();
    for (pid, agent) in marked {
        let mut line = Vec::new();
        let mut at = parents.get(&pid).copied().flatten();
        let ends = loop {
            match at {
                Some(parent) if parent <= 1 => break true,
                Some(parent) => match marks.get(&parent) {
                    Some(Mark::Hidden) if line.len() < parents.len() => {
                        line.push(parent);
                        at = parents.get(&parent).copied().flatten();
                    }
                    Some(Mark::Agent(above)) => break above == agent,
                    _ => break false,
                },
                None => break false,
            }
        };
        if ends {
            for hidden in line {
                owner.entry(hidden).or_insert(agent);
            }
        }
    }
    procs
        .iter()
        .filter_map(|p| {
            let agent = owner.get(&p.pid)?;
            Some(Reading {
                pid: p.pid,
                start: p.start,
                agent: Some((*agent).to_owned()),
                memory: p.memory,
                protected: claudes.contains(&p.pid)
                    || p.name == "claude"
                    || claude_exe.is_some_and(|exe| p.exe.as_deref() == Some(exe)),
                name: p.name.clone(),
            })
        })
        .collect()
}

/// The real machine: `sysinfo` for processes and environments, `pidrusage` for macOS footprints.
pub struct Live {
    system: System,
    marks: Marks,
    /// AMG6: the canonical path of the program the Daemon launches as Claude Code.
    claude_exe: Option<PathBuf>,
    /// The pids of the Agents' `claude` programs, asked afresh at each reading.
    claudes: Box<dyn Fn() -> HashSet<u32> + Send>,
    /// AMG8: the Agents whose run is live, asked afresh at each reading.
    live: Box<dyn Fn() -> HashSet<String> + Send>,
}

impl Live {
    /// `sockets` are this Daemon's `RUPD_SOCKET`s; `claude_exe` the program it launches as Claude
    /// Code.
    pub fn new(
        sockets: Vec<OsString>,
        claude_exe: Option<PathBuf>,
        claudes: impl Fn() -> HashSet<u32> + Send + 'static,
        live: impl Fn() -> HashSet<String> + Send + 'static,
    ) -> Self {
        Self {
            system: System::new(),
            marks: Marks::new(sockets),
            claude_exe,
            claudes: Box::new(claudes),
            live: Box::new(live),
        }
    }
}

impl Source for Live {
    fn sample(&mut self) -> Sample {
        self.system.refresh_memory();
        self.system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing()
                .with_memory()
                .with_exe(UpdateKind::OnlyIfNotSet),
        );
        let claudes = (self.claudes)();
        let own = std::process::id();
        let found: Vec<Proc> = self
            .system
            .processes()
            .iter()
            // Linux lists each thread as a process sharing its process's RSS; counting them
            // would charge one Agent's memory once per thread.
            .filter(|(_, p)| p.thread_kind().is_none())
            .map(|(pid, p)| Proc {
                pid: pid.as_u32(),
                parent: p.parent().map(Pid::as_u32),
                start: p.start_time(),
                name: p.name().to_string_lossy().into_owned(),
                memory: p.memory(),
                exe: p.exe().map(Path::to_path_buf),
            })
            .collect();
        let live: HashSet<(u32, u64)> = found.iter().map(|p| (p.pid, p.start)).collect();
        let marks = &mut self.marks;
        let system = &mut self.system;
        let mut readings = read(&found, own, &claudes, self.claude_exe.as_deref(), |p| {
            marks.mark(p.pid, p.start, || {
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
            })
        });
        for r in &mut readings {
            if let Some(f) = footprint(r.pid) {
                r.memory = f;
            }
        }
        self.marks.keep(&live);
        Sample {
            readings,
            ram: self.system.total_memory(),
            level: pressure(),
            live: (self.live)(),
        }
    }

    fn end(&mut self, pid: u32, kill: Kill) {
        use rustix::process::{Pid, kill_process};
        let signal = match kill {
            Kill::Term => rustix::process::Signal::TERM,
            Kill::Force => rustix::process::Signal::KILL,
        };
        if let Some(pid) = i32::try_from(pid).ok().and_then(Pid::from_raw) {
            let _ = kill_process(pid, signal);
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

/// What one reaping returns.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Reaped {
    /// The processes to signal now.
    pub kills: Vec<(u32, Kill)>,
    /// Each Agent whose last left process is gone, with how many processes it left.
    pub over: Vec<(String, usize)>,
}

/// AMG8: ends the processes an ended Agent left: SIGTERM at the first reading that finds one,
/// SIGKILL at each reading from `GRACE` later while it runs.
#[derive(Default)]
pub struct Reaper {
    termed: HashMap<(u32, u64), (String, Instant)>,
    /// Processes signalled per Agent whose reaping is not over.
    counts: HashMap<String, usize>,
}

impl Reaper {
    /// An Agent counts as ended when it is not in `live` and none of its readings is
    /// `protected`: while its own program runs, every process it started is its.
    pub fn reap(&mut self, readings: &[Reading], live: &HashSet<String>, now: Instant) -> Reaped {
        let running: HashSet<&str> = readings
            .iter()
            .filter(|r| r.protected)
            .filter_map(|r| r.agent.as_deref())
            .collect();
        let left: Vec<(&Reading, &str)> = readings
            .iter()
            .filter_map(|r| Some((r, r.agent.as_deref()?)))
            .filter(|(r, agent)| !r.protected && !live.contains(*agent) && !running.contains(agent))
            .collect();
        let keys: HashSet<(u32, u64)> = left.iter().map(|(r, _)| (r.pid, r.start)).collect();
        self.termed.retain(|key, _| keys.contains(key));
        let mut signals = Vec::new();
        for (r, agent) in left {
            match self.termed.get(&(r.pid, r.start)) {
                None => {
                    self.termed
                        .insert((r.pid, r.start), (agent.to_owned(), now));
                    *self.counts.entry(agent.to_owned()).or_default() += 1;
                    signals.push((r.pid, Kill::Term));
                }
                Some((_, at)) if now.duration_since(*at) >= GRACE => {
                    signals.push((r.pid, Kill::Force));
                }
                Some(_) => {}
            }
        }
        let open: HashSet<&str> = self.termed.values().map(|(a, _)| a.as_str()).collect();
        let mut over: Vec<(String, usize)> = self
            .counts
            .iter()
            .filter(|(agent, _)| !open.contains(agent.as_str()))
            .map(|(agent, n)| (agent.clone(), *n))
            .collect();
        over.sort();
        for (agent, _) in &over {
            self.counts.remove(agent);
        }
        Reaped {
            kills: signals,
            over,
        }
    }
}

/// A tick that waits one second and never stops.
pub fn every_second() -> impl FnMut() -> bool + Send + 'static {
    || {
        std::thread::sleep(TICK);
        true
    }
}

/// AMG4: the sampler on its own thread. Per tick it reads once, decides, ends with SIGKILL and
/// reports each end to `told`; it stops when `tick` returns false. `budget` is the sum Agents may
/// hold, half the machine's RAM when `None`. `lock` pins the Daemon's memory first. AMG8: on the
/// same reading it reaps what ended Agents left, and reports each finished Agent to `reaped`.
pub fn spawn(
    mut source: impl Source,
    budget: Option<u64>,
    lock: bool,
    mut tick: impl FnMut() -> bool + Send + 'static,
    mut told: impl FnMut(End) + Send + 'static,
    mut reaped: impl FnMut(String, usize) + Send + 'static,
) -> std::io::Result<std::thread::JoinHandle<()>> {
    std::thread::Builder::new()
        .name("memory-guard".into())
        .spawn(move || {
            if lock {
                lock_memory();
            }
            let mut reaper = Reaper::default();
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
                    source.end(pid, Kill::Force);
                }
                let swept = reaper.reap(&sample.readings, &sample.live, Instant::now());
                for (pid, kill) in swept.kills {
                    source.end(pid, kill);
                }
                for (agent, n) in swept.over {
                    reaped(agent, n);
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
            start: 1,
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
        let mut marks = Marks::new(vec![SOCK.into()]);
        let mut reads = 0;
        for _ in 0..3 {
            let got = marks.mark(7, 100, || {
                reads += 1;
                env("45")
            });
            assert_eq!(got, Mark::Agent("45".into()));
        }
        assert_eq!(reads, 1);
        assert_eq!(
            marks.mark(7, 200, || {
                reads += 1;
                env("46")
            }),
            Mark::Agent("46".into())
        );
        assert_eq!(reads, 2);
        assert_eq!(
            marker(
                &[
                    OsString::from("ROUNDUP_AGENT_ID=3"),
                    OsString::from(format!("{SOCKET}{SOCK}"))
                ],
                &[SOCK.into()]
            ),
            Mark::Other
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
        };
        let procs = vec![
            proc(10, 1, "daemon", GB),
            proc(11, 10, "rup", 40 * GB),
            proc(12, 11, "helper", 40 * GB),
            proc(20, 1, "python3", 40 * GB),
        ];
        let got = read(&procs, 10, &HashSet::new(), None, |_| {
            Mark::Agent("N".into())
        });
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
        let mut marks = Marks::new(vec![SOCK.into()]);
        let got = read(&procs, 10, &HashSet::new(), Some(&claude), |p| {
            marks.mark(p.pid, p.start, || {
                env(p.pid).into_iter().map(OsString::from).collect()
            })
        });
        assert_eq!(got.iter().map(|r| r.pid).collect::<Vec<_>>(), vec![20, 23]);
        assert_eq!(decide(&got, 1, 1), vec![20]);
    }

    #[test]
    fn amg8_a_hidden_parent_up_to_init_is_the_agents() {
        let proc = |pid, parent| Proc {
            pid,
            parent: Some(parent),
            start: 1,
            name: "sh".into(),
            memory: GB,
            exe: None,
        };
        let procs = vec![
            proc(30, 1),
            proc(31, 30),
            proc(32, 31),
            proc(40, 2),
            proc(41, 40),
            proc(42, 41),
        ];
        let got = read(&procs, 10, &HashSet::new(), None, |p| match p.pid {
            32 | 42 => Mark::Agent("N".into()),
            40 => Mark::Other,
            _ => Mark::Hidden,
        });
        assert_eq!(
            got.iter().map(|r| r.pid).collect::<HashSet<_>>(),
            [30, 31, 32, 42].into(),
            "a hidden line under a process with no mark of this Daemon's is not N's"
        );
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
                live: HashSet::new(),
            }
        }
        fn end(&mut self, _: u32, _: Kill) {}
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
            |_, _| {},
        )
        .unwrap()
        .join()
        .unwrap();
        let seen = seen.lock().unwrap();
        assert_eq!(seen.0, 3, "one reading per tick");
        assert!(seen.1.iter().all(|id| *id != std::thread::current().id()));
    }

    #[test]
    fn amg8_an_ended_agents_processes_get_term_then_kill() {
        let live: HashSet<String> = ["2".to_owned()].into();
        let readings = [
            reading(10, Some("1"), GB, "sh"),
            reading(11, Some("1"), GB, "sleep"),
            reading(20, Some("2"), GB, "sh"),
            reading(30, Some("3"), GB, "sleep"),
            reading(31, Some("3"), GB, "claude"),
            reading(40, None, GB, "zsh"),
        ];
        let mut reaper = Reaper::default();
        let t0 = Instant::now();
        let first = reaper.reap(&readings, &live, t0);
        assert_eq!(first.kills, vec![(10, Kill::Term), (11, Kill::Term)]);
        assert!(first.over.is_empty());
        let early = reaper.reap(&readings, &live, t0 + GRACE / 2);
        assert!(early.kills.is_empty(), "no KILL before the grace");
        let late = reaper.reap(&readings[1..], &live, t0 + GRACE);
        assert_eq!(late.kills, vec![(11, Kill::Force)]);
        let gone = reaper.reap(&readings[2..], &live, t0 + GRACE * 2);
        assert_eq!(
            gone,
            Reaped {
                kills: vec![],
                over: vec![("1".to_owned(), 2)]
            },
            "one count per Agent, once"
        );
        assert_eq!(
            reaper.reap(&readings[2..], &live, t0 + GRACE * 3),
            Reaped::default()
        );
    }

    #[test]
    fn amg8_a_reused_pid_is_termed_afresh() {
        let mut reaper = Reaper::default();
        let t0 = Instant::now();
        let first = [reading(10, Some("1"), GB, "sleep")];
        reaper.reap(&first, &HashSet::new(), t0);
        let reused = [Reading {
            start: 2,
            ..reading(10, Some("1"), GB, "sleep")
        }];
        let again = reaper.reap(&reused, &HashSet::new(), t0 + GRACE);
        assert_eq!(again.kills, vec![(10, Kill::Term)]);
    }
}
