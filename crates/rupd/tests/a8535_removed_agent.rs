//! A8535, A8551: a line for a removed Agent leaves the Spool; one for an Agent the Rail may not
//! have listed yet stays.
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

fn left(root: &Path) -> Vec<String> {
    std::fs::read_to_string(root.join("spool"))
        .unwrap_or_default()
        .lines()
        .map(|l| {
            serde_json::from_str::<Value>(l).unwrap()["id"]
                .as_str()
                .unwrap()
                .to_owned()
        })
        .collect()
}

/// A Daemon whose `agent.signal` answers `not_found` for `a1` and `c3`, and whose `rail.tree`
/// lists `nodes`. Returns the reports it applied.
fn daemon(socket: &Path, nodes: Vec<&'static str>) -> Arc<Mutex<Vec<String>>> {
    let listener = UnixListener::bind(socket).unwrap();
    let applied = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&applied);
    tokio::spawn(async move {
        loop {
            let (stream, _) = listener.accept().await.unwrap();
            let (seen, nodes) = (Arc::clone(&seen), nodes.clone());
            tokio::spawn(async move {
                let mut lines = BufReader::new(stream).lines();
                let _identify = lines.next_line().await.unwrap().unwrap();
                let call: Value =
                    serde_json::from_str(&lines.next_line().await.unwrap().unwrap()).unwrap();
                let reply = if call["method"] == "rail.tree" {
                    let tree: Vec<Value> = nodes.iter().map(|id| json!({"id": id})).collect();
                    json!({"jsonrpc": "2.0", "id": 2, "result": tree})
                } else {
                    let report = call["params"]["report"].as_str().unwrap().to_owned();
                    if report.starts_with("a1:") || report.starts_with("c3:") {
                        let agent = &report[..2];
                        json!({"jsonrpc": "2.0", "id": 2, "error":
                            {"code": rpc::code::NOT_FOUND, "message": format!("not found: agent {agent}")}})
                    } else if report.starts_with("d4:") {
                        json!({"jsonrpc": "2.0", "id": 2, "error":
                            {"code": rpc::code::INTERNAL, "message": "boom"}})
                    } else {
                        seen.lock().push(report);
                        json!({"jsonrpc": "2.0", "id": 2, "result": null})
                    }
                };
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
async fn a8535a_a_removed_agents_lines_are_dropped() {
    let dir = tempfile::tempdir().unwrap();
    let (root, socket) = (dir.path().join("rupq"), dir.path().join("rupd.sock"));
    spool(&root, &["a1:7", "b2:3", "a1:8"]);
    let applied = daemon(&socket, vec!["b2"]);

    assert_eq!(rupd::drain::drain_once(&root, &socket).await, 3);
    assert_eq!(applied.lock().clone(), ["b2:3"]);
    assert!(left(&root).is_empty());
}

#[tokio::test]
async fn a8535b_a_refused_line_other_than_a_removed_agent_stays() {
    let dir = tempfile::tempdir().unwrap();
    let (root, socket) = (dir.path().join("rupq"), dir.path().join("rupd.sock"));
    spool(&root, &["d4:1", "d4:2"]);
    daemon(&socket, vec!["b2"]);

    assert_eq!(rupd::drain::drain_once(&root, &socket).await, 0);
    assert_eq!(left(&root), ["d4:1", "d4:2"]);
}

#[tokio::test]
async fn a8551a_a_line_for_an_unlisted_live_agent_stays() {
    let dir = tempfile::tempdir().unwrap();
    let (root, socket) = (dir.path().join("rupq"), dir.path().join("rupd.sock"));
    spool(&root, &["c3:4", "c3:5"]);
    daemon(&socket, vec![]);

    assert_eq!(rupd::drain::drain_once(&root, &socket).await, 0);
    assert_eq!(left(&root), ["c3:4", "c3:5"]);
}

#[tokio::test]
async fn a8551b_a_line_is_dropped_only_after_the_rail_has_listed() {
    let dir = tempfile::tempdir().unwrap();
    let (root, socket) = (dir.path().join("rupq"), dir.path().join("rupd.sock"));
    spool(&root, &["a1:7"]);
    daemon(&socket, vec!["b2"]);

    assert_eq!(rupd::drain::drain_once(&root, &socket).await, 1);
    assert!(left(&root).is_empty());
}
