//! A8535: a removed Agent's Spool lines leave the Spool; any other refusal keeps the line.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use std::path::Path;
use std::sync::Arc;

use parking_lot::Mutex;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixListener;

fn spool(root: &Path, ids: &[&str]) {
    let text: String = ids
        .iter()
        .map(|id| {
            format!(
                "{}\n",
                json!({"id": id, "method": "agent.signal", "params": {"report": id}})
            )
        })
        .collect();
    std::fs::create_dir_all(root).unwrap();
    std::fs::write(root.join("spool"), text).unwrap();
}

/// A Daemon that answers each line of an Agent with `refuse(report)`'s error, or a result for `None`;
/// it records every report it receives.
fn daemon(
    socket: &Path,
    refuse: impl Fn(&str) -> Option<Value> + Send + Sync + 'static,
) -> Arc<Mutex<Vec<String>>> {
    let listener = UnixListener::bind(socket).unwrap();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let (log, refuse) = (Arc::clone(&seen), Arc::new(refuse));
    tokio::spawn(async move {
        loop {
            let (stream, _) = listener.accept().await.unwrap();
            let (log, refuse) = (Arc::clone(&log), Arc::clone(&refuse));
            tokio::spawn(async move {
                let mut lines = BufReader::new(stream).lines();
                let _identify = lines.next_line().await.unwrap().unwrap();
                let call: Value =
                    serde_json::from_str(&lines.next_line().await.unwrap().unwrap()).unwrap();
                let report = call["params"]["report"].as_str().unwrap().to_owned();
                log.lock().push(report.clone());
                let reply = match refuse(&report) {
                    Some(error) => json!({"jsonrpc": "2.0", "id": 2, "error": error}),
                    None => json!({"jsonrpc": "2.0", "id": 2, "result": null}),
                };
                let _ = lines
                    .get_mut()
                    .write_all(format!("{reply}\n").as_bytes())
                    .await;
            });
        }
    });
    seen
}

#[tokio::test]
async fn a8535a_a_removed_agents_lines_are_dropped() {
    let dir = tempfile::tempdir().unwrap();
    let (root, socket) = (dir.path().join("rupq"), dir.path().join("rupd.sock"));
    spool(&root, &["a1:7", "a1:8", "b2:3"]);
    let seen = daemon(&socket, |report| {
        report
            .starts_with("a1:")
            .then(|| json!({"code": rpc::code::NOT_FOUND, "message": "not found: agent a1"}))
    });

    assert_eq!(rupd::drain::drain_once(&root, &socket).await, 3);
    assert!(rpc::spool::pending(&root).unwrap().is_empty());
    assert!(seen.lock().contains(&"b2:3".to_owned()));

    let before = seen.lock().len();
    assert_eq!(rupd::drain::drain_once(&root, &socket).await, 0);
    assert_eq!(seen.lock().len(), before);
}

#[tokio::test]
async fn a8535b_a_refused_line_other_than_a_removed_agent_stays() {
    for error in [
        json!({"code": rpc::code::NOT_FOUND, "message": "not found: agent zz"}),
        json!({"code": rpc::code::NOT_FOUND, "message": "not found: terminal t1"}),
        json!({"code": -32603, "message": "the method failed"}),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let (root, socket) = (dir.path().join("rupq"), dir.path().join("rupd.sock"));
        spool(&root, &["a1:7", "a1:8"]);
        daemon(&socket, move |_| Some(error.clone()));

        assert_eq!(rupd::drain::drain_once(&root, &socket).await, 0);
        assert_eq!(rpc::spool::pending(&root).unwrap().len(), 2);
    }

    // No Daemon answers: the lines stay too.
    let dir = tempfile::tempdir().unwrap();
    let (root, socket) = (dir.path().join("rupq"), dir.path().join("none.sock"));
    spool(&root, &["a1:7", "a1:8"]);
    assert_eq!(rupd::drain::drain_once(&root, &socket).await, 0);
    assert_eq!(rpc::spool::pending(&root).unwrap().len(), 2);
}
