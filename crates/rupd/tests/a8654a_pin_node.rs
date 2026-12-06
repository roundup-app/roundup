//! A8654a: `rail.tree`'s Agent node carries the pin, with the facts in order, and no field without one.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]
use std::sync::Arc;

use rpc::Client;
use serde_json::json;
use tokio::net::UnixListener;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a8654a_the_pin_reaches_the_rail_node_over_a_real_daemon() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("rupd.sock");
    let (daemon, watchers) = rupd::Daemon::open(dir.path()).unwrap();
    let bound = UnixListener::bind(&socket).unwrap();
    let server = tokio::spawn(async move {
        let _ = rupd::serve(bound, Arc::new(daemon), watchers).await;
    });
    let db = rusqlite::Connection::open(dir.path().join("project.db")).unwrap();
    db.execute(
        "INSERT INTO nodes(id,kind,name,parent,ord,attempt,terminal_id) VALUES (1,'agent','Plain',NULL,0,1,'t1')",
        [],
    )
    .unwrap();
    db.execute(
        "INSERT INTO nodes(id,kind,name,parent,ord,attempt,terminal_id,pin) VALUES (2,'agent','Pinned',NULL,1,1,'t2',?)",
        [r#"{"facts":["b","a"],"draft":"d"}"#],
    )
    .unwrap();
    let user = Client::connect(&socket).await.unwrap();
    let tree = user.request("rail.tree", json!({})).await.unwrap();
    let node = |id: &str| {
        tree.as_array()
            .unwrap()
            .iter()
            .find(|node| node["id"] == id)
            .unwrap()
            .clone()
    };
    assert_eq!(node("2")["pin"], json!({"facts": ["b", "a"], "draft": "d"}));
    assert!(node("1").get("pin").is_none());
    server.abort();
}
