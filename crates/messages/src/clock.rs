//! The push clock: one task that sleeps until a pass is due.

use super::*;

/// B22: sends the pushed digests whose window ended by the Daemon's clock, and retries the
/// Messages whose receipt is overdue. It sleeps on `Inner::work` until the earliest moment a pass
/// reports due (a retry by its schedule, a window's end); a new Message, a push or a Rail event
/// wakes it early, and with nothing due it neither reads nor writes the store.
pub(crate) fn spawn_push_clock(inner: std::sync::Weak<Inner>, work: Arc<tokio::sync::Notify>) {
    use std::time::Duration;
    tokio::spawn(async move {
        loop {
            settle().await;
            let Some(inner) = inner.upgrade() else {
                break;
            };
            let due = Messages {
                inner: Arc::clone(&inner),
            }
            .clock_pass()
            .await;
            #[cfg(test)]
            let _ = inner.completed.send("clock");
            let now = (inner.clock)();
            drop(inner);
            match due {
                Some(due) => {
                    let wait = Duration::from_millis(
                        due.saturating_sub(now).clamp(0, i64::MAX / 4) as u64,
                    );
                    tokio::select! {
                        () = tokio::time::sleep(wait) => {}
                        () = work.notified() => {}
                    }
                }
                None => work.notified().await,
            }
        }
    });
}

/// A burst of events owes one pass, not one each.
async fn settle() {
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
}
