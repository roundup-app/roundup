//! OC8721: the sweep reads the Rail only after a fact it read has changed.

use std::sync::atomic::{AtomicI64, Ordering};

use super::*;
use crate::failure;
use crate::inbox::tests::{BatchInbox, BatchRail, live, pending};

fn open(dir: &std::path::Path) -> (Messages, Arc<BatchRail>, Arc<BatchInbox>, Arc<AtomicI64>) {
    let rail = Arc::new(BatchRail::default());
    let mut busy = live("m");
    busy.door_mut().unwrap().status = Some(Status {
        kind: Kind::Working,
        ..busy.status().cloned().expect("live node has a Status")
    });
    lock(&rail.nodes).push(busy);
    for i in 0..5_000 {
        lock(&rail.nodes).push(live(&format!("filler-{i}")));
    }
    let now = Arc::new(AtomicI64::new(100_000));
    let clock = now.clone();
    let env = Env {
        touches: Arc::new(Touches::in_memory().unwrap()),
        clock: Arc::new(move || clock.load(Ordering::SeqCst)),
        fault: Arc::new(|_| Ok(())),
    };
    let inbox = Arc::new(BatchInbox::default());
    let messages = Messages::open_with(dir, Bus::new(), rail.clone(), env).unwrap();
    messages.set_inbox(inbox.clone());
    lock(&messages.inner.store)
        .set_generation(
            "m",
            crate::store::ReceiverState {
                attempt: 1,
                revision: 2,
                closed_revision: -1,
                closed: false,
            },
        )
        .unwrap();
    (messages, rail, inbox, now)
}

#[tokio::test]
async fn oc8721a_an_unchanged_sweep_pass_allocates_under_1mb() {
    let dir = tempfile::tempdir().unwrap();
    let (messages, _, _, _) = open(dir.path());
    pending(&messages, &Actor::daemon(), "first");
    let inner = &messages.inner;
    assert!(failure::sweep(inner).await);
    let mut still_pending = false;
    let counted = {
        let mut pass = std::pin::pin!(failure::sweep(inner));
        let waker = std::task::Waker::noop();
        let mut cx = std::task::Context::from_waker(waker);
        allocation_counter::measure(|| {
            if let std::task::Poll::Ready(p) = pass.as_mut().poll(&mut cx) {
                still_pending = p;
            }
        })
    };
    assert!(
        still_pending,
        "an unchanged pass still reports a pending Message"
    );
    assert!(
        counted.bytes_total < 1_000_000,
        "{} bytes",
        counted.bytes_total
    );
}

#[tokio::test]
async fn oc8721b_a_changed_receiver_is_read_and_delivered() {
    let dir = tempfile::tempdir().unwrap();
    let (messages, rail, inbox, now) = open(dir.path());
    let note = pending(&messages, &Actor::daemon(), "first");
    let inner = &messages.inner;
    failure::sweep(inner).await;
    let mut idle = lock(&rail.nodes)[0].clone();
    idle.door_mut().unwrap().status.as_mut().unwrap().kind = Kind::Idle;
    lock(&rail.nodes)[0] = idle;
    failure::rail_changed(inner);
    failure::sweep(inner).await;
    now.fetch_add(30_000, Ordering::SeqCst);
    failure::sweep(inner).await;
    let written: Vec<Vec<u32>> = lock(&inbox.batches)
        .iter()
        .map(|batch| batch.iter().map(|w| w.0).collect())
        .collect();
    assert_eq!(written, vec![vec![note.id]]);
}
