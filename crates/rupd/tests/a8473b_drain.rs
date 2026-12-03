//! A8473b: the Daemon drains the Spool once, in `seq` order per Agent, against a socket that answers.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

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

async fn hold(slow: Duration) {
    tokio::time::sleep(slow).await;
}

/// A Daemon that records each `agent.signal` report and answers it after `slow` for Agent `a1`.
fn daemon(socket: &Path, slow: Duration) -> Arc<Mutex<Vec<String>>> {
    let listener = UnixListener::bind(socket).unwrap();
    let applied = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&applied);
    tokio::spawn(async move {
        loop {
            let (stream, _) = listener.accept().await.unwrap();
            let seen = Arc::clone(&seen);
            tokio::spawn(async move {
                let mut lines = BufReader::new(stream).lines();
                let _identify = lines.next_line().await.unwrap().unwrap();
                let call: Value =
                    serde_json::from_str(&lines.next_line().await.unwrap().unwrap()).unwrap();
                let report = call["params"]["report"].as_str().unwrap().to_owned();
                if report.starts_with("a1:") {
                    hold(slow).await;
                }
                seen.lock().push(report);
                let reply = json!({"jsonrpc": "2.0", "id": 2, "result": null});
                lines
                    .get_mut()
                    .write_all(format!("{reply}\n").as_bytes())
                    .await
                    .unwrap();
            });
        }
    });
    applied
}

#[tokio::test]
async fn a8473b_a_drain_applies_each_line_once_in_seq_order() {
    let dir = tempfile::tempdir().unwrap();
    let (root, socket) = (dir.path().join("rupq"), dir.path().join("rupd.sock"));
    spool(&root, &["a1:7", "b2:3", "a1:8"]);
    let applied = daemon(&socket, Duration::from_millis(300));

    let started = std::time::Instant::now();
    assert_eq!(rupd::drain::drain_once(&root, &socket).await, 3);
    // B2 is not held behind A1's slow answers: both A1 lines wait 300 ms one after the other.
    assert!(started.elapsed() >= Duration::from_millis(600));
    let applied = applied.lock().clone();
    assert_eq!(applied[0], "b2:3");
    let a1: Vec<_> = applied.iter().filter(|r| r.starts_with("a1:")).collect();
    assert_eq!(a1, ["a1:7", "a1:8"]);

    assert_eq!(
        rupd::drain::drain_once(&root, &socket).await,
        0,
        "a line is applied once"
    );
    assert_eq!(applied.len(), 3);
}

#[tokio::test]
async fn a8473b_a_restart_mid_drain_repeats_no_line() {
    let dir = tempfile::tempdir().unwrap();
    let (root, socket) = (dir.path().join("rupq"), dir.path().join("rupd.sock"));
    spool(&root, &["a1:1", "a1:2"]);

    // No Daemon: both lines stay, in order.
    assert_eq!(rupd::drain::drain_once(&root, &socket).await, 0);
    assert_eq!(rpc::spool::pending(&root).unwrap().len(), 2);

    // One line left the Spool before the Daemon went away: only the other is sent after it returns.
    rpc::spool::remove(&root, "a1:1").unwrap();
    let applied = daemon(&socket, Duration::ZERO);
    assert_eq!(rupd::drain::drain_once(&root, &socket).await, 1);
    assert_eq!(*applied.lock(), ["a1:2"]);
}

#[tokio::test]
async fn a8473b_a_daemon_that_does_not_know_the_agent_leaves_its_line() {
    let dir = tempfile::tempdir().unwrap();
    let (root, other, mine) = (
        dir.path().join("rupq"),
        dir.path().join("other.sock"),
        dir.path().join("mine.sock"),
    );
    spool(&root, &["a1:1", "b2:1"]);
    let refuse = UnixListener::bind(&other).unwrap();
    tokio::spawn(async move {
        loop {
            let (stream, _) = refuse.accept().await.unwrap();
            tokio::spawn(async move {
                let mut lines = BufReader::new(stream).lines();
                let _identify = lines.next_line().await.unwrap();
                let _call = lines.next_line().await.unwrap();
                let reply = json!({"jsonrpc": "2.0", "id": 2, "error": {"code": -32004, "message": "not found"}});
                let _ = lines
                    .get_mut()
                    .write_all(format!("{reply}\n").as_bytes())
                    .await;
            });
        }
    });
    assert_eq!(rupd::drain::drain_once(&root, &other).await, 0);
    assert_eq!(rpc::spool::pending(&root).unwrap().len(), 2);

    let applied = daemon(&mine, Duration::ZERO);
    assert_eq!(rupd::drain::drain_once(&root, &mine).await, 2);
    assert_eq!(applied.lock().len(), 2);
}
