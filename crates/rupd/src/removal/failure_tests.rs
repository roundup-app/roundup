use super::tests::call;
use super::*;
use serde_json::{Value, json};
use std::time::Duration;

#[tokio::test(flavor = "multi_thread")]
async fn rm9142a_the_failure_event_names_the_failed_step_and_cause() {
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
    let (text, causes) = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            if let contracts::EventData::RailRemovalFailed {
                operation,
                ids,
                text,
                causes,
            } = events.recv().await.unwrap().data
            {
                assert_eq!((operation.as_str(), ids), ("op1", vec!["1".to_owned()]));
                break (text, causes);
            }
        }
    })
    .await
    .unwrap();
    assert!(!text.contains('\n'));
    assert_eq!(
        causes
            .iter()
            .map(|c| (c.id.as_str(), c.step, c.message.contains("kill failed")))
            .collect::<Vec<_>>(),
        vec![("1", contracts::RemovalStep::Stop, true)]
    );
    let tree = call(&daemon, "rail.tree", Value::Null).await.unwrap();
    assert_eq!(tree[0]["id"], "1");
}

async fn failure_of(events: &mut rpc::Live, operation: &str) -> Vec<String> {
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            if let contracts::EventData::RailRemovalFailed {
                operation: op, ids, ..
            } = events.recv().await.unwrap().data
                && op == operation
            {
                break ids;
            }
        }
    })
    .await
    .unwrap()
}

fn ids_of(tree: &Value) -> Vec<String> {
    tree.as_array()
        .unwrap()
        .iter()
        .map(|n| n["id"].as_str().unwrap().to_owned())
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn rf8741b_a_failed_agent_returns_alone() {
    let dir = tempfile::tempdir().unwrap();
    let killed = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let seen = killed.clone();
    let daemon = crate::test_daemon_with_agents(dir.path(), move |agents| {
        agents.with_terminal_kills(move |terminal| {
            let seen = seen.clone();
            async move {
                if terminal == "t2" {
                    return Err(RpcError::internal("kill failed"));
                }
                seen.lock().unwrap().push(terminal);
                Ok(())
            }
        })
    })
    .unwrap();
    let db = rusqlite::Connection::open(dir.path().join("project.db")).unwrap();
    for n in 1..=3 {
        db.execute(
            "INSERT INTO nodes(id,kind,name,ord,terminal_id) VALUES(?1,'agent',?2,?1,?3)",
            rusqlite::params![n, format!("agent{n}"), format!("t{n}")],
        )
        .unwrap();
    }
    let mut events = daemon.bus.subscribe();
    call(
        &daemon,
        "rail.removeSelection",
        json!({"ids":["1","2","3"],"operation":"op1","worktree":"discard"}),
    )
    .await
    .unwrap();
    assert_eq!(failure_of(&mut events, "op1").await, vec!["2".to_owned()]);
    let tree = call(&daemon, "rail.tree", Value::Null).await.unwrap();
    assert_eq!(ids_of(&tree), vec!["2".to_owned()]);
    let mut stopped = killed.lock().unwrap().clone();
    stopped.sort();
    assert_eq!(stopped, vec!["t1".to_owned(), "t3".to_owned()]);
    let project: String = db
        .query_row("SELECT id FROM deliverable_project", [], |r| r.get(0))
        .unwrap();
    call(
        &daemon,
        "rail.restore",
        json!({"project":project,"operation":"op1"}),
    )
    .await
    .unwrap();
    let mut restored = ids_of(&call(&daemon, "rail.tree", Value::Null).await.unwrap());
    restored.sort();
    assert_eq!(restored, vec!["1", "2", "3"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn rf8741c_a_second_failure_returns_the_row_and_sends_the_event() {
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
    for operation in ["op1", "op2"] {
        call(
            &daemon,
            "rail.removeSelection",
            json!({"ids":["1"],"operation":operation,"worktree":"discard"}),
        )
        .await
        .unwrap();
        assert_eq!(
            failure_of(&mut events, operation).await,
            vec!["1".to_owned()]
        );
        let tree = call(&daemon, "rail.tree", Value::Null).await.unwrap();
        assert_eq!(ids_of(&tree), vec!["1".to_owned()]);
    }
}
