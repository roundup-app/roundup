use super::tests::call;
use super::*;
use serde_json::{Value, json};
use std::time::Duration;

#[tokio::test(flavor = "multi_thread")]
async fn rf8741a_a_failed_background_step_returns_the_row_and_sends_the_failure() {
    let dir = tempfile::tempdir().unwrap();
    let daemon = crate::test_daemon_with_agents(dir.path(), |agents| {
        agents.with_terminal_kills(|_| async { Err(RpcError::internal("kill failed")) })
    })
    .unwrap();
    let db = rusqlite::Connection::open(dir.path().join("project.db")).unwrap();
    db.execute(
        "INSERT INTO nodes(id,kind,name,ord,terminal_id) VALUES(1,'agent','stuck',0,'t1')",
        [],
    )
    .unwrap();
    let mut events = daemon.bus.subscribe();
    call(
        &daemon,
        "rail.removeSelection",
        json!({"ids":["1"],"operation":"op1","worktree":"discard"}),
    )
    .await
    .unwrap();
    let text = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            if let contracts::EventData::RailRemovalFailed {
                operation,
                ids,
                text,
            } = events.recv().await.unwrap().data
            {
                assert_eq!((operation.as_str(), ids), ("op1", vec!["1".to_owned()]));
                break text;
            }
        }
    })
    .await
    .unwrap();
    assert!(!text.contains('\n'));
    let tree = call(&daemon, "rail.tree", Value::Null).await.unwrap();
    assert_eq!(tree[0]["id"], "1");
}
