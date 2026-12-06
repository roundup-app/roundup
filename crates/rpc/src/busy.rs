//! What the Daemon did since it started: per RPC method and per periodic pass, a call count and
//! the wall-clock time spent (waits included, not CPU). The registry is one process-wide table of atomics; a request takes only the
//! table's read lock, and the write lock once per name.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock, RwLock};
use std::time::Instant;

use contracts::common::{BusyKind, BusyRow};

#[derive(Default)]
struct Counter {
    calls: AtomicU64,
    nanos: AtomicU64,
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

/// Counts one call of `name` when dropped, with the time since `start` returned it.
pub struct Busy {
    counter: Arc<Counter>,
    began: Instant,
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
    }
}

impl Drop for Busy {
    fn drop(&mut self) {
        let nanos = u64::try_from(self.began.elapsed().as_nanos()).unwrap_or(u64::MAX);
        self.counter.calls.fetch_add(1, Ordering::Relaxed);
        // A call that ran is never read as no time.
        self.counter
            .nanos
            .fetch_add(nanos.max(1), Ordering::Relaxed);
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
