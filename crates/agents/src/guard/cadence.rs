//! AMG9: when the guard reads: on a change, not on a tick.

use std::time::Duration;

/// Time between two readings while changes keep coming.
const TICK: Duration = Duration::from_secs(1);
/// Readings follow each `TICK` until this long passes with no change.
const SETTLE: Duration = Duration::from_secs(10);
/// A reading even when no change was seen.
const REPAIR: Duration = Duration::from_secs(30);

/// AMG9: when the next reading is due. A change makes one due within `TICK`; readings then follow
/// each `TICK` until `SETTLE` passes with no change; the `REPAIR` timer reads once whatever was seen.
pub struct Cadence {
    due: Duration,
    busy_until: Duration,
}

impl Cadence {
    /// The first reading is due at once.
    pub fn new() -> Self {
        Self {
            due: Duration::ZERO,
            busy_until: Duration::ZERO,
        }
    }

    /// A change was seen at `now`.
    pub fn changed(&mut self, now: Duration) {
        self.busy_until = now + SETTLE;
        self.due = self.due.min(now + TICK);
    }

    /// A reading was taken at `now`.
    pub fn read(&mut self, now: Duration) {
        self.due = now + if now < self.busy_until { TICK } else { REPAIR };
    }

    /// How long from `now` until the next reading.
    pub fn wait(&self, now: Duration) -> Duration {
        self.due.saturating_sub(now)
    }
}

impl Default for Cadence {
    fn default() -> Self {
        Self::new()
    }
}

/// What the sampler waits on: a change, or the end of a timeout.
pub enum Woken {
    Change,
    Timeout,
    Stop,
}

/// AMG9: a tick that returns when `cadence` says a reading is due. `wait` blocks for at most the
/// given time and says what ended it; `now` is the clock.
pub fn on_change(
    mut wait: impl FnMut(Duration) -> Woken + Send + 'static,
    mut now: impl FnMut() -> Duration + Send + 'static,
) -> impl FnMut() -> bool + Send + 'static {
    let mut cadence = Cadence::new();
    move || {
        loop {
            match wait(cadence.wait(now())) {
                Woken::Change => cadence.changed(now()),
                Woken::Stop => return false,
                Woken::Timeout if cadence.wait(now()).is_zero() => {
                    cadence.read(now());
                    return true;
                }
                Woken::Timeout => {}
            }
        }
    }
}

/// `on_change` over a channel of change notices and the real clock.
pub fn on_changes(changes: std::sync::mpsc::Receiver<()>) -> impl FnMut() -> bool + Send + 'static {
    use std::sync::mpsc::RecvTimeoutError;
    let start = std::time::Instant::now();
    on_change(
        move |limit| match changes.recv_timeout(limit) {
            Ok(()) => Woken::Change,
            Err(RecvTimeoutError::Timeout) => Woken::Timeout,
            Err(RecvTimeoutError::Disconnected) => Woken::Stop,
        },
        move || start.elapsed(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A virtual clock: `wait` advances it by the timeout, or by the time a change arrives.
    fn run(events: &[(u64, bool)], until: u64) -> Vec<u64> {
        use std::cell::Cell;
        use std::rc::Rc;
        let clock = Rc::new(Cell::new(Duration::ZERO));
        let mut queue: Vec<u64> = events.iter().filter(|e| e.1).map(|e| e.0).collect();
        queue.reverse();
        let mut cadence = Cadence::new();
        let mut reads = vec![];
        // The first reading is the start's; changes are fed as they fall due.
        cadence.read(Duration::ZERO);
        reads.push(0);
        loop {
            let now = clock.get();
            let limit = cadence.wait(now);
            let next_change = queue.last().map(|t| Duration::from_secs(*t));
            match next_change {
                Some(t) if t <= now + limit => {
                    queue.pop();
                    clock.set(t.max(now));
                    cadence.changed(clock.get());
                }
                _ => {
                    clock.set(now + limit);
                    if clock.get().as_secs() > until {
                        return reads;
                    }
                    cadence.read(clock.get());
                    reads.push(clock.get().as_secs());
                }
            }
        }
    }

    #[test]
    fn amg9_quiet_trees_cause_no_reading_in_60_s() {
        let reads = run(&[], 60);
        assert_eq!(
            reads,
            vec![0, 30, 60],
            "only the start and the repair timer read"
        );
    }

    #[test]
    fn amg9_a_start_an_end_or_a_pressure_change_is_read_within_1_s() {
        let reads = run(&[(5, true)], 8);
        assert!(reads.contains(&6), "{reads:?}");
    }

    #[test]
    fn amg9_a_burst_is_read_each_second_until_10_s_are_quiet() {
        let reads = run(&[(2, true), (4, true)], 40);
        let burst: Vec<u64> = reads
            .iter()
            .copied()
            .filter(|t| *t > 0 && *t < 30)
            .collect();
        assert_eq!(burst, (3..=14).collect::<Vec<_>>(), "{reads:?}");
    }

    #[test]
    fn amg9_the_repair_timer_reads_once_in_30_s() {
        let reads = run(&[], 45);
        assert_eq!(reads, vec![0, 30]);
    }

    #[test]
    fn amg9_on_change_blocks_until_a_reading_is_due() {
        let (tx, rx) = std::sync::mpsc::channel();
        let mut tick = on_changes(rx);
        assert!(tick(), "the first reading is due at once");
        tx.send(()).unwrap();
        let begun = std::time::Instant::now();
        assert!(tick());
        assert!(begun.elapsed() < Duration::from_secs(3));
        drop(tx);
        assert!(!tick(), "a closed channel stops the sampler");
    }
}
