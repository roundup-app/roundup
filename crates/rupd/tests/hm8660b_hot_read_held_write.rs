//! HM8660b: each hot method replies within 100 ms while another connection holds a write lock on
//! `project.db` and a Todo write queues behind it.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]
use std::sync::Arc;
use std::time::Duration;

use rpc::Client;
use serde_json::{Value, json};
use tokio::net::UnixListener;

fn params(method: &str, id: &str) -> Value {
    match method {
        "agent.signal" => {
            json!({"id": id, "attempt": "1", "payload": {"hook_event_name": "Notification"}})
        }
        "pad.delete" => json!({"id": id, "name": "none"}),
        "link.read" => json!({"url": "http://127.0.0.1:9/"}),
        "import.list" => json!({"period": "month"}),
        "message.reconcileWork"
        | "agent.printedCommands"
        | "agent.made"
        | "agent.worktreeState" => {
            json!({"id": id})
        }
        _ => json!({}),
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn hm8660b_a_hot_read_answers_while_a_write_is_held() {
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("rupd.sock");
    let (daemon, watchers) = rupd::Daemon::open(dir.path()).unwrap();
    let server = tokio::spawn(rupd::serve(
        UnixListener::bind(&socket).unwrap(),
        Arc::new(daemon),
        watchers,
    ));
    let path = dir.path().join("project.db");
    rusqlite::Connection::open(&path)
        .unwrap()
        .execute(
            "INSERT INTO nodes(id,kind,name,parent,ord,attempt,terminal_id) VALUES (1,'agent','A',NULL,0,1,'t')",
            [],
        )
        .unwrap();
    let id = "1".to_owned();
    let agent = Client::connect(&socket).await.unwrap();
    agent
        .request(
            "daemon.identify",
            json!({"actor": {"kind": "agent", "id": id, "parent": null}}),
        )
        .await
        .unwrap();
    // `import.list` is not here: it starts the vendor sidecar, a process, not a lock wait (Issue #9349).
    let methods = [
        "rail.tree",
        "agent.signal",
        "agent.worktreeState",
        "agent.made",
        "pad.list",
        "pad.delete",
        "message.reconcileWork",
        "agent.printedCommands",
        "link.read",
    ];
    for method in methods {
        let _ = agent.request(method, params(method, &id)).await;
    }

    let (locked, release) = std::sync::mpsc::channel::<()>();
    let (held, ready) = std::sync::mpsc::channel::<()>();
    let writer = std::thread::spawn(move || {
        let db = rusqlite::Connection::open(path).unwrap();
        db.execute_batch("BEGIN IMMEDIATE").unwrap();
        held.send(()).unwrap();
        let _ = release.recv_timeout(Duration::from_secs(5));
        db.execute_batch("COMMIT").unwrap();
    });
    ready.recv().unwrap();
    let queued = Client::connect(&socket).await.unwrap();
    let todo_write =
        tokio::spawn(async move { queued.request("todo.create", json!({"title": "t"})).await });
    tokio::time::sleep(Duration::from_millis(300)).await;

    for method in methods {
        tokio::time::timeout(
            Duration::from_millis(100),
            agent.request(method, params(method, &id)),
        )
        .await
        .unwrap_or_else(|_| panic!("{method} waited on the held write"))
        .ok();
    }
    let _ = locked.send(());
    let _ = todo_write.await;
    writer.join().unwrap();
    server.abort();
}
