use crate::inbox::tests::{live, pending, setup};

use super::*;
use std::collections::HashMap;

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

fn digest(weight: u32) -> crate::pushes::Payload {
    crate::pushes::Payload::Digest {
        entries: Vec::new(),
        stands_for: weight,
    }
}

#[tokio::test(start_paused = true)]
async fn rc8901c_rail_tree_counts_without_reading_messages() {
    let dir = tempfile::tempdir().unwrap();
    let (messages, _rail, _) = setup(dir.path());
    let _ = pending(&messages, &Actor::user(), "a");
    let _ = crate::inbox::tests::pending_as(&messages, &Actor::user(), "d", &digest(3));
    let kept = messages.waiting_counts().await.unwrap();
    assert_eq!(kept.get("m"), Some(&4));
    lock(&messages.inner.store)
        .db
        .execute_batch("DROP TABLE messages")
        .unwrap();
    assert_eq!(messages.waiting_counts().await.unwrap(), kept);
    assert_eq!(messages.waiting_counts_unquiet().await.unwrap().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn rc8901c_counts_equal_a_fresh_count_after_any_sequence() {
    let dir = tempfile::tempdir().unwrap();
    let (messages, _rail, _) = setup(dir.path());
    let daemon = Actor::daemon();
    let mut ids = Vec::new();
    let fresh = |with_quiet: bool| {
        let store = lock(&messages.inner.store);
        let pending = store.pending_all().unwrap();
        let payloads = store.payloads(&pending).unwrap();
        let mut counts: HashMap<String, u32> = HashMap::new();
        for message in &pending {
            let payload = payloads.of(message);
            let quiet = (payload.is_digest() || crate::pushes::is_passive(message))
                && !store.in_flight(message.id).unwrap();
            if with_quiet || !quiet {
                *counts.entry(message.to.clone()).or_default() += payload.weight();
            }
        }
        counts
    };
    let check = |step: &str| {
        let (quiet, unquiet) = (fresh(true), fresh(false));
        let store = lock(&messages.inner.store);
        assert_eq!(store.door_waiting(true).unwrap(), quiet, "{step}");
        assert_eq!(store.door_waiting(false).unwrap(), unquiet, "{step}");
    };
    ids.push(pending(&messages, &Actor::user(), "note").id);
    ids.push(crate::inbox::tests::pending_as(&messages, &Actor::user(), "d", &digest(3)).id);
    ids.push(
        crate::inbox::tests::pending_as(&messages, &daemon, "[settled] x", &Default::default()).id,
    );
    ids.push(crate::inbox::tests::pending_as(&messages, &daemon, "other", &Default::default()).id);
    check("sent");
    for id in &ids {
        lock(&messages.inner.store).record_flight(*id, 1).unwrap();
        check("in flight");
    }
    lock(&messages.inner.store)
        .record_flight(ids[1], 2)
        .unwrap();
    check("typed again");
    lock(&messages.inner.store).clear_flight(ids[2]).unwrap();
    check("flight cleared");
    let set = |sql: &str, id: u32| {
        lock(&messages.inner.store)
            .db
            .execute(sql, rusqlite::params![id])
            .unwrap();
    };
    set(
        "UPDATE messages SET status = 'delivered' WHERE id = ?1",
        ids[0],
    );
    check("delivered");
    set(
        "UPDATE messages SET status = 'dropped' WHERE id = ?1",
        ids[2],
    );
    check("dropped");
    lock(&messages.inner.store).clear_flights_to("m").unwrap();
    check("flights cleared");
    set("DELETE FROM messages WHERE id = ?1", ids[1]);
    check("deleted");
    set(
        "UPDATE messages SET status = 'pending' WHERE id = ?1",
        ids[0],
    );
    check("pending again");
}
