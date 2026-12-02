//! CC6: a hand-off that stopped an Agent ends with a fresh Agent on the Rail, or shows `error`,
//! through a real Daemon, a fake `claude`, and an injected clock.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]
use std::os::unix::fs::PermissionsExt;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::Duration;

use rpc::Client;
use serde_json::{Value, json};
use tokio::net::UnixListener;

const BOUND: Duration = Duration::from_secs(10);

struct Run {
    client: Client,
    now: Arc<AtomicI64>,
    _dir: tempfile::TempDir,
    old: String,
    _server: tokio::task::JoinHandle<()>,
}

async fn tree(client: &Client) -> Vec<Value> {
    client
        .request("rail.tree", Value::Null)
        .await
        .unwrap()
        .as_array()
        .unwrap()
        .clone()
}

impl Run {
    async fn start() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path();
        let fake = project.join("fake-claude");
        let script = String::from(
            "#!/bin/sh\nif [ \"$1\" = plugin ] && [ \"$2\" = test ]; then echo 'Q11 runtime hook closure: 1 pass'; exit 0; fi\nwhile read line; do :; done\n",
        );
        std::fs::write(&fake, script).unwrap();
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
        let rup = project.join("rup");
        std::fs::write(&rup, "").unwrap();
        let launcher = agents::claude_code::Launcher::new(
            fake.to_str().unwrap(),
            project.join("claude.json"),
            rup,
            None,
        );
        let now = Arc::new(AtomicI64::new(1));
        let clock = Arc::clone(&now);
        let (daemon, watchers) = rupd::test_support::daemon_with_clock(
            project,
            &project.join("data"),
            launcher,
            move || clock.load(Ordering::SeqCst),
        );
        let socket = project.join("rupd.sock");
        let listener = UnixListener::bind(&socket).unwrap();
        let server = tokio::spawn(async move {
            let _ = rupd::serve(listener, Arc::new(daemon), watchers).await;
        });
        let client = Client::connect(&project.join("rupd.sock")).await.unwrap();
        let old = client
            .request(
                "agent.spawn",
                json!({"name":"worker","cwd":project,"parent":null,
                    "order":{"kind":"work","title":"Sweep","ask":"sweep the data","done":"it is swept","limits":["no deploy"]}}),
            )
            .await
            .unwrap();
        let id = old["id"].as_str().unwrap().to_owned();
        client
            .request(
                "agent.signal",
                json!({"id":id,"attempt":old["attempt"],"payload":{"hook_event_name":"Stop",
                    "usage":{"input_tokens":125000}}}),
            )
            .await
            .unwrap();
        Self {
            client,
            now,
            _dir: dir,
            old: id,
            _server: server,
        }
    }

    /// The note appears, which stops the Agent, and is gone before the Daemon reads it.
    async fn write_and_lose_note(&self) {
        self.write_note().await;
        let name = format!("note-{}", self.old);
        self.client
            .request(
                "pad.delete",
                json!({"name": name, "operation": "lose-note"}),
            )
            .await
            .unwrap();
    }

    async fn write_note(&self) {
        let name = format!("note-{}", self.old);
        let made = tokio::time::timeout(BOUND, async {
            loop {
                let text = json!({"name": name, "text": "Next step: finish the sweep"});
                if self.client.request("pad.create", text).await.is_ok() {
                    return;
                }
                tokio::task::yield_now().await;
            }
        })
        .await;
        made.unwrap();
    }

    async fn advance(&self, ms: i64) {
        let mut tick = tokio::time::interval(Duration::from_millis(60));
        for _ in 0..(ms / 1000) {
            self.now.fetch_add(1000, Ordering::SeqCst);
            tick.tick().await;
        }
    }

    async fn old_node(&self) -> Option<Value> {
        tree(&self.client)
            .await
            .into_iter()
            .find(|n| n["id"] == self.old.as_str())
    }
}

#[tokio::test]
async fn cc6_a_failed_pad_read_is_retried_and_starts_the_fresh_agent() {
    let run = Run::start().await;
    run.write_and_lose_note().await;
    run.advance(10_000).await;
    run.write_note().await;
    run.advance(10_000).await;
    tokio::time::timeout(BOUND, async {
        loop {
            let now = tree(&run.client).await;
            if run.old_node().await.is_none() && now.iter().any(|n| n["id"] != run.old.as_str()) {
                return;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("one fresh Agent takes the old one's place");
}

#[tokio::test]
async fn cc6_a_hand_off_that_never_starts_shows_error_on_the_rail() {
    let run = Run::start().await;
    run.write_and_lose_note().await;
    run.advance(70_000).await;
    let node = run
        .old_node()
        .await
        .expect("the old Agent stays on the Rail");
    assert_eq!(node["status"]["kind"], "error", "{node}");
}
