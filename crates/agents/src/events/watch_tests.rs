use std::sync::Arc;

use serde_json::json;

use crate::tests::*;

#[tokio::test]
async fn a8684a_a_signal_for_an_unknown_agent_starts_no_watch_and_a_removed_one_drops_it() {
    let (dir, _, shared) = shared_over_temp_dir(Arc::new(|| 0));
    let path = dir.path().join("t.jsonl");
    std::fs::write(&path, "").unwrap();
    let payload = json!({"hook_event_name":"PostToolUse","transcript_path":path});
    let inbox = &shared.events.inbox;
    // Scans return early without an observer, so set one: the gate alone must stop the watch.
    inbox.observer.set(Arc::new(|_, _| {})).ok().unwrap();
    shared.follow_transcript("999", &payload);
    assert!(inbox.watches.lock().unwrap().is_empty());
    assert!(inbox.transcripts.lock().unwrap().is_empty());
    let id = running_agent(&shared, None);
    shared.follow_transcript(&id, &payload);
    assert_eq!(inbox.watches.lock().unwrap().len(), 1);
    inbox.forget(&id);
    assert!(inbox.watches.lock().unwrap().is_empty());
    assert!(inbox.transcripts.lock().unwrap().is_empty());
}
