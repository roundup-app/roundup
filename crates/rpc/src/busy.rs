//! What the Daemon did since it started: per RPC method and per periodic pass, a call count, the
//! wall-clock time spent (waits included) and the CPU time used (CB8787a): the CPU of the thread
//! that ran the call, plus that of each child the call waited for through `output` (CB8787b). The
//! registry is one process-wide table of atomics; a request takes only the table's read lock, and
//! the write lock once per name.

use std::cell::RefCell;
use std::collections::HashMap;
use std::future::{Future, poll_fn};
use std::io::{self, Read};
use std::path::Path;
use std::pin::pin;
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock, RwLock};
use std::thread::{self, ThreadId};
use std::time::Instant;

use rustix::time::{ClockId, clock_gettime};
use wait4::Wait4;

use contracts::common::{BusyKind, BusyRow};

#[derive(Default)]
struct Counter {
    calls: AtomicU64,
    nanos: AtomicU64,
    cpu_nanos: AtomicU64,
}

type Table = RwLock<HashMap<(BusyKind, String), Arc<Counter>>>;

fn table() -> &'static Table {
    static TABLE: OnceLock<Table> = OnceLock::new();
    TABLE.get_or_init(Table::default)
}

fn counter(kind: BusyKind, name: &str) -> Arc<Counter> {
    let key = (kind, name.to_owned());
    if let Some(found) = table().read().unwrap_or_else(|e| e.into_inner()).get(&key) {
        return Arc::clone(found);
    }
    let mut write = table().write().unwrap_or_else(|e| e.into_inner());
    Arc::clone(write.entry(key).or_default())
}

thread_local! {
    /// The counter of the scoped call being polled on this thread, which `output` adds a child's CPU to.
    static CURRENT: RefCell<Option<Arc<Counter>>> = const { RefCell::new(None) };
}

fn thread_cpu_nanos() -> u64 {
    let now = clock_gettime(ClockId::ThreadCPUTime);
    u64::try_from(now.tv_sec)
        .unwrap_or_default()
        .saturating_mul(1_000_000_000)
        .saturating_add(u64::try_from(now.tv_nsec).unwrap_or_default())
}

/// Counts one call of `name` when dropped, with the time since `start` returned it. A guard counts
/// the CPU of its own thread; it takes none from a drop on another thread, so a call that awaits
/// runs inside `method_scope`.
pub struct Busy {
    counter: Arc<Counter>,
    began: Instant,
    cpu: (ThreadId, u64),
}

/// Start timing one call of an RPC method.
pub fn method(name: &str) -> Busy {
    start(BusyKind::Method, name)
}

/// Start timing one run of a periodic pass.
pub fn pass(name: &str) -> Busy {
    start(BusyKind::Pass, name)
}

fn start(kind: BusyKind, name: &str) -> Busy {
    Busy {
        counter: counter(kind, name),
        began: Instant::now(),
        cpu: (thread::current().id(), thread_cpu_nanos()),
    }
}

/// Run `fut` as one call of an RPC method, counting the CPU of every stretch on the thread that polled it.
pub async fn method_scope<F: Future>(name: &str, fut: F) -> F::Output {
    scoped(BusyKind::Method, name, fut).await
}

async fn scoped<F: Future>(kind: BusyKind, name: &str, fut: F) -> F::Output {
    let counter = counter(kind, name);
    let began = Instant::now();
    let mut fut = pin!(fut);
    let out = poll_fn(|cx| {
        let before = thread_cpu_nanos();
        let outer = CURRENT.replace(Some(Arc::clone(&counter)));
        let polled = fut.as_mut().poll(cx);
        CURRENT.set(outer);
        counter
            .cpu_nanos
            .fetch_add(thread_cpu_nanos().saturating_sub(before), Ordering::Relaxed);
        polled
    })
    .await;
    record(&counter, began);
    out
}

fn record(counter: &Counter, began: Instant) {
    let nanos = u64::try_from(began.elapsed().as_nanos()).unwrap_or(u64::MAX);
    counter.calls.fetch_add(1, Ordering::Relaxed);
    // A call that ran is never read as no time.
    counter.nanos.fetch_add(nanos.max(1), Ordering::Relaxed);
}

/// The kind a child is counted under: its program and first subcommand (`git status`, `wt list`, `ps`).
fn spawn_kind(command: &Command) -> String {
    let program = Path::new(command.get_program())
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let sub = command.get_args().map(|a| a.to_string_lossy()).find(|a| {
        a.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
            && !a.contains(['/', '=', '.', ' '])
    });
    match sub {
        Some(sub) => format!("{program} {sub}"),
        None => program,
    }
}

/// Run `command` to its end like `Command::output`, and add the child's user and system CPU time
/// (`wait4` rusage) to the scoped call that is running it and to the `spawn` row of its kind. Every
/// spawn site that waits goes through here; a child that fails to start or exits non-zero still counts.
pub fn output(command: &mut Command) -> io::Result<Output> {
    let row = counter(BusyKind::Spawn, &spawn_kind(command));
    let began = Instant::now();
    let out = run(command, &row);
    record(&row, began);
    out
}

fn run(command: &mut Command, row: &Counter) -> io::Result<Output> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let mut stderr = child.stderr.take();
    let errors = thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(pipe) = stderr.as_mut() {
            let _ = pipe.read_to_end(&mut bytes);
        }
        bytes
    });
    let mut stdout = Vec::new();
    if let Some(mut pipe) = child.stdout.take() {
        pipe.read_to_end(&mut stdout)?;
    }
    let used = child.wait4()?;
    let cpu = used.rusage.utime + used.rusage.stime;
    let nanos = u64::try_from(cpu.as_nanos()).unwrap_or(u64::MAX);
    row.cpu_nanos.fetch_add(nanos, Ordering::Relaxed);
    CURRENT.with_borrow(|current| {
        if let Some(counter) = current {
            counter.cpu_nanos.fetch_add(nanos, Ordering::Relaxed);
        }
    });
    Ok(Output {
        status: used.status,
        stdout,
        stderr: errors.join().unwrap_or_default(),
    })
}

impl Drop for Busy {
    fn drop(&mut self) {
        record(&self.counter, self.began);
        let (thread, at) = self.cpu;
        if thread::current().id() == thread {
            self.counter
                .cpu_nanos
                .fetch_add(thread_cpu_nanos().saturating_sub(at), Ordering::Relaxed);
        }
    }
}

/// Every counter, busiest first; a tie goes by name.
pub fn snapshot() -> Vec<BusyRow> {
    let mut rows: Vec<BusyRow> = table()
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .map(|((kind, name), c)| BusyRow {
            name: name.clone(),
            kind: *kind,
            calls: c.calls.load(Ordering::Relaxed),
            wall_ms: c.nanos.load(Ordering::Relaxed) as f64 / 1e6,
            cpu_ms: c.cpu_nanos.load(Ordering::Relaxed) as f64 / 1e6,
        })
        .collect();
    rows.sort_by(|a, b| {
        b.wall_ms
            .total_cmp(&a.wall_ms)
            .then_with(|| a.name.cmp(&b.name))
    });
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cpu_ms(name: &str) -> f64 {
        snapshot()
            .into_iter()
            .find(|r| r.name == name)
            .unwrap()
            .cpu_ms
    }

    #[tokio::test]
    async fn cb8787b_a_waited_child_adds_its_cpu_time() {
        let spin =
            "import time\nt = time.process_time()\nwhile time.process_time() - t < 0.2: pass";
        method_scope("cb8787b_spin", async {
            output(Command::new("python3").args(["-c", spin])).unwrap()
        })
        .await;
        method_scope("cb8787b_sleep", async {
            output(Command::new("sleep").arg("0.2")).unwrap()
        })
        .await;
        let (spun, slept) = (cpu_ms("cb8787b_spin"), cpu_ms("cb8787b_sleep"));
        assert!(spun >= 160.0, "a spinning child adds {spun} ms");
        assert!(slept < 5.0, "a sleeping child adds {slept} ms");
    }

    fn spawn_row(name: &str) -> BusyRow {
        snapshot()
            .into_iter()
            .find(|r| r.kind == BusyKind::Spawn && r.name == name)
            .unwrap()
    }

    #[test]
    fn cs8908a_spawn_row_counts_calls_wall_and_child_cpu() {
        let spin =
            "import time\nt = time.process_time()\nwhile time.process_time() - t < 0.2: pass";
        output(Command::new("python3").args(["-c", spin])).unwrap();
        output(Command::new("sleep").arg("0.2")).unwrap();
        let (spun, slept) = (spawn_row("python3"), spawn_row("sleep"));
        assert_eq!((spun.calls, slept.calls), (1, 1));
        assert!(
            spun.cpu_ms >= 160.0,
            "a spinning child adds {} ms",
            spun.cpu_ms
        );
        assert!(
            slept.cpu_ms < 5.0,
            "a sleeping child adds {} ms",
            slept.cpu_ms
        );
        assert!(slept.wall_ms >= 190.0);
    }

    #[test]
    fn cs8908a_spawn_row_counts_a_child_that_fails() {
        assert!(output(&mut Command::new("cs8908a-no-such-program")).is_err());
        assert_eq!(spawn_row("cs8908a-no-such-program").calls, 1);
        output(Command::new("sh").args(["-c", "exit 3"])).unwrap();
        assert_eq!(spawn_row("sh").calls, 1);
    }

    #[test]
    fn a_child_is_named_by_program_and_subcommand() {
        let mut git = Command::new("/usr/bin/git");
        git.args(["-C", "/tmp/x", "-c", "a=b", "status", "--porcelain"]);
        assert_eq!(spawn_kind(&git), "git status");
        assert_eq!(spawn_kind(&Command::new("ps")), "ps");
    }

    #[test]
    fn a_dropped_timer_adds_one_call_and_some_time() {
        for _ in 0..3 {
            drop(pass("busy_unit_pass"));
        }
        let row = snapshot()
            .into_iter()
            .find(|row| row.name == "busy_unit_pass")
            .unwrap();
        assert_eq!((row.calls, row.kind), (3, BusyKind::Pass));
        assert!(row.wall_ms > 0.0);
    }
}
