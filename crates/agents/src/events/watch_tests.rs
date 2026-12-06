use std::sync::Arc;

use rpc::Module;
use serde_json::json;

use crate::tests::*;

#[tokio::test]
async fn sp8684e_observing_an_unknown_agent_starts_no_watcher() {
    let (dir, bus, shared) = shared_over_temp_dir(Arc::new(|| 0));
    let path = dir.path().join("t.jsonl");
    std::fs::write(&path, "").unwrap();
    // Scans return early without an observer, so set one: the gate alone must stop the watch.
    shared
        .events
        .inbox
        .observer
        .set(Arc::new(|_, _| {}))
        .ok()
        .unwrap();
    let agents = owner_agents(Arc::clone(&shared), dir.path());
    let ctx = rpc::Ctx {
        actor: contracts::Actor::user(),
        bus,
        touches: Arc::new(provenance::Touches::in_memory().unwrap()),
    };
    let entries = || std::fs::read_dir(dir.path()).unwrap().count();
    let before = entries();

    let Err(err) = agents
        .call_reply(
            &ctx,
            "agent.signal",
            json!({"id":"999","attempt":"1","payload":{"hook_event_name":"PostToolUse","transcript_path":path}}),
        )
        .await
    else {
        panic!("observe answered an unknown Agent")
    };

    assert_eq!(err.code, rpc::code::NOT_FOUND);
    assert!(shared.events.inbox.watches.lock().unwrap().is_empty());
    assert!(shared.events.inbox.transcripts.lock().unwrap().is_empty());
    assert_eq!(entries(), before);
}
