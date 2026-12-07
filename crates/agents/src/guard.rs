//! AMG1–AMG4, AMG6, AMG8–AMG10: the memory guard. A process is an Agent's when its environment holds
//! `ROUNDUP_AGENT` and one of this Daemon's own `RUPD_SOCKET`s; when the Agents' processes together pass the budget, or the Mac's memory
//! pressure runs critical, the largest of them is ended with SIGKILL. A stopped process keeps its
//! memory, so nothing is stopped, and nothing is resumed or rerun afterwards. AMG8: a helper an
//! Agent's tools left behind is ended at any size. AMG10: the same reading ends every process left
//! by an Agent that has ended.

use std::collections::HashSet;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::Instant;

mod cadence;
pub mod marks;
mod platform;
mod reap;
pub use cadence::{Cadence, Woken, on_change, on_changes};
use marks::{Mark, Marks, Proc, leftover_helpers, read};
pub use platform::{Notifier, notices};
use reap::Reaper;

use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

/// The `kern.memorystatus_vm_pressure_level` at which the Mac's memory is critical.
const CRITICAL: u8 = 4;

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
        pub(super) const GB: u64 = 1 << 30;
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
    /// AMG10: the Agents whose run is live, read after `readings`.
    pub live: HashSet<String>,
    /// AMG8: the leftover helpers to end, whatever their size.
    pub helpers: Vec<u32>,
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
    /// AMG10: the Agents whose run is live, asked afresh at each reading.
    live: Box<dyn Fn() -> HashSet<String> + Send>,
    /// AMG10: set when an Agent ends; the next reading then also asks the init process's children.
    ended: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// AMG1: the pids a reading marked, kept as roots so one that reparents to init after its
    /// parent exits stays the Agent's.
    marked: HashSet<u32>,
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
            ended: std::sync::Arc::default(),
            marked: HashSet::new(),
        }
    }
}

impl Live {
    /// AMG10: what tells the guard an Agent ended, so its next reading finds a process the Agent
    /// left re-parented to the init process before any reading saw it.
    pub fn agent_ended(&self) -> impl Fn() + Send + Sync + 'static {
        let ended = std::sync::Arc::clone(&self.ended);
        move || ended.store(true, std::sync::atomic::Ordering::SeqCst)
    }

    /// AMG10: the init process's children marked as one of this Daemon's Agents.
    fn left_at_init(&mut self, own: u32) -> Vec<u32> {
        let mut left = Vec::new();
        for pid in self.children(1) {
            let Some(p) = self.proc(pid).filter(|p| p.pid != own) else {
                continue;
            };
            let system = &mut self.system;
            if matches!(
                self.marks
                    .mark(p.pid, p.start, || environ_of(system, p.pid)),
                Mark::Agent(_)
            ) {
                left.push(pid);
            }
        }
        left
    }
}

/// The environment of `pid`, empty when it is gone or hidden.
fn environ_of(system: &mut System, pid: u32) -> Vec<OsString> {
    let pid = Pid::from_u32(pid);
    system.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[pid]),
        false,
        ProcessRefreshKind::nothing().with_environ(UpdateKind::Always),
    );
    system
        .process(pid)
        .map(|p| p.environ().to_vec())
        .unwrap_or_default()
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
pub(crate) fn children_of(pid: u32) -> Vec<u32> {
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
        let live_agents = (self.live)();
        let mut roots: HashSet<u32> = claudes.union(&self.marked).copied().collect();
        if self.ended.swap(false, std::sync::atomic::Ordering::SeqCst) {
            roots.extend(self.left_at_init(own));
        }
        let found = trees(self, &roots);
        let live: HashSet<(u32, u64)> = found.iter().map(|p| (p.pid, p.start)).collect();
        let marks = &mut self.marks;
        let system = &mut self.system;
        let mut environ = |p: &Proc| environ_of(system, p.pid);
        let helpers = leftover_helpers(&found, own, |p| marks.mark(p.pid, p.start, || environ(p)));
        let mut readings = read(&found, own, &claudes, self.claude_exe.as_deref(), |p| {
            marks.mark(p.pid, p.start, || environ(p))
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
            live: live_agents,
            helpers,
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

/// `tick`, but while no Agent has a program and `busy` (an ended Agent's process was left at the
/// last reading, AMG10) is false, the thread first parks until `park` wakes it. Each wake earns one
/// reading, so an Agent's end is read even when its program was the last.
pub fn parked_without_program(
    park: Park,
    has_program: impl Fn() -> bool + Send + 'static,
    mut tick: impl FnMut(bool) -> bool + Send + 'static,
) -> impl FnMut(bool) -> bool + Send + 'static {
    move |busy| {
        if !busy && !has_program() {
            park.wait();
        }
        tick(busy)
    }
}

/// AMG4: the sampler on its own thread. Per tick it reads once, decides, ends with SIGKILL and
/// reports each end to `told`; it stops when `tick`, given the reaper's `busy`, returns false. `budget` is the sum Agents may
/// hold, half the machine's RAM when `None`. `lock` pins the Daemon's memory first. AMG10: on the
/// same reading it reaps what ended Agents left, and reports each finished Agent to `reaped`.
pub fn spawn(
    mut source: impl Source,
    budget: Option<u64>,
    lock: bool,
    mut tick: impl FnMut(bool) -> bool + Send + 'static,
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
            while tick(reaper.busy()) {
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
                    source.end(pid, Kill::Force);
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
    use std::time::Duration;

    pub(super) const GB: u64 = 1 << 30;

    pub(super) fn reading(pid: u32, agent: Option<&str>, memory: u64, name: &str) -> Reading {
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
                helpers: vec![],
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
            move |_| {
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
            move |_| {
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
                    live: HashSet::new(),
                    helpers: vec![],
                }
            }
            fn end(&mut self, _: u32, _: Kill) {}
        }
        spawn(
            Count(Arc::clone(&readings)),
            None,
            false,
            tick,
            drop,
            |_, _| {},
        )
        .unwrap();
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
