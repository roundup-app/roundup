use crate::inbox::tests::{live, pending, setup};

use super::*;

#[tokio::test(start_paused = true)]
async fn rc8901d_a_rename_event_records_the_name_and_a_read_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let (messages, rail, _) = setup(dir.path());
    let mut sender = live("a");
    sender.name = "first".into();
    lock(&rail.nodes).push(sender);
    let changes = || lock(&messages.inner.store).db.total_changes();
    let before = changes();
    load_rail_nodes(&messages.inner).await.unwrap();
    assert_eq!(changes(), before);
    assert_eq!(
        lock(&messages.inner.store).sender_name("a").unwrap(),
        "an Agent that is gone"
    );
    observe_rail_nodes(&messages.inner).await.unwrap();
    assert_eq!(
        lock(&messages.inner.store).sender_name("a").unwrap(),
        "first"
    );
    lock(&messages.inner.store)
        .record_sender_name("a", "renamed")
        .unwrap();
    let _ = pending(&messages, &Actor::user(), "after");
    assert_eq!(
        lock(&messages.inner.store).sender_name("a").unwrap(),
        "renamed"
    );
}
