//! T9432b, T9432c through a real Daemon with fake `claude` and the fake clock.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]
#[path = "support/rupd_harness.rs"]
mod rupd_harness;

use std::path::{Path, PathBuf};
use std::time::Duration;

use contracts::agent::RailNode;
use rpc::Client;
use serde_json::{Value, json};

const BOUND: Duration = Duration::from_secs(30);
const DAY_MS: i64 = 86_400_000;
/// Local midnight of 1970-01-03 is before this in every time zone, and after the first clock.
const AFTER: i64 = 4 * DAY_MS;

struct Scene {
    daemon: rupd_harness::Rupd,
    _dir: tempfile::TempDir,
    _data: tempfile::TempDir,
    clock: PathBuf,
    user: Client,
    owner: String,
}

impl Scene {
    async fn start() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        let clock = dir.path().join("clock");
        std::fs::write(&clock, "0").unwrap();
        let rupd = PathBuf::from(env!("CARGO_BIN_EXE_rupd"));
        let rup = rupd.with_file_name("rup");
        assert!(rup.is_file(), "cargo build -p rup first");
        let fake = Path::new(env!("CARGO_MANIFEST_DIR")).join("../rup/tests/e2e/fake_claude.py");
        let daemon = rupd_harness::start(&rupd, dir.path(), true, |command| {
            command
                .current_dir(dir.path())
                .env("CLAUDE_CONFIG_DIR", dir.path().join("claude-config"))
                .env("ROUNDUP_RUP_BIN", &rup)
                .env("ROUNDUP_CLAUDE_BIN", &fake)
                .env("ROUNDUP_DATA_DIR", data.path())
                .env("RUPD_MESSAGES_CLOCK", &clock)
                .env("RUPD_AGENTS_CLOCK", &clock);
        });
        let user = Client::connect(&daemon.socket).await.unwrap();
        let node = user
            .request(
                "agent.spawn",
                json!({ "cwd": dir.path(), "prompt": null, "name": "owner" }),
            )
            .await
            .unwrap();
        let owner = serde_json::from_value::<RailNode>(node).unwrap().base.id;
        Self {
            daemon,
            _dir: dir,
            _data: data,
            clock,
            user,
            owner,
        }
    }

    async fn todo(&self, params: Value) -> u64 {
        self.user.request("todo.create", params).await.unwrap()["id"]
            .as_u64()
            .unwrap()
    }

    fn set_clock(&self, ms: i64) {
        std::fs::write(&self.clock, ms.to_string()).unwrap();
    }

    async fn notes(&self) -> Vec<String> {
        let listed = self
            .user
            .request("message.list", json!({ "to": self.owner }))
            .await
            .unwrap();
        listed
            .as_array()
            .unwrap()
            .iter()
            .map(|m| m["body"].as_str().unwrap().to_owned())
            .filter(|body| body.starts_with("[kill date]"))
            .collect()
    }

    /// The entries Needs you lists for the Todo `id`: its unread comments.
    async fn unread(&self, id: u64) -> usize {
        let got = self.user.request("todo.unread", Value::Null).await.unwrap();
        got.as_array()
            .unwrap()
            .iter()
            .filter(|u| u["todo"] == id)
            .count()
    }

    async fn wait<F, Fut>(&self, mut ready: F)
    where
        F: FnMut() -> Fut,
        Fut: std::future::Future<Output = bool>,
    {
        let mut sub = Client::connect(&self.daemon.socket).await.unwrap();
        sub.request("events.subscribe", Value::Null).await.unwrap();
        tokio::time::timeout(BOUND, async {
            while !ready().await {
                let _ = tokio::time::timeout(Duration::from_millis(50), sub.next_event()).await;
            }
        })
        .await
        .expect("kill date not fired");
    }
}

#[tokio::test]
async fn t9432b_the_date_sends_one_note_to_an_agent_owner() {
    let s = Scene::start().await;
    let id = s
        .todo(
            json!({"title": "ship it", "owner": {"kind": "agent", "id": s.owner, "parent": null},
                     "metric": "10 signups", "kill_on": "1970-01-03"}),
        )
        .await;
    assert!(s.notes().await.is_empty());
    s.set_clock(AFTER);
    s.wait(|| async { !s.notes().await.is_empty() }).await;
    let notes = s.notes().await;
    assert_eq!(
        notes,
        [format!(
            "[kill date] todo {id}: ship it\nmetric: 10 signups\nkill_on: 1970-01-03"
        )]
    );
    let todo = s.user.request("todo.get", json!({"id": id})).await.unwrap();
    assert_eq!(todo["done"], false);
    assert_eq!(todo["kill_on"], "1970-01-03");
    // A later event re-runs the timer; the date fires no second time.
    s.todo(json!({"title": "other"})).await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(s.notes().await.len(), 1);
    // A new date fires again, and completing before the date cancels it.
    s.user
        .request("todo.update", json!({"id": id, "kill_on": "1970-01-04"}))
        .await
        .unwrap();
    s.wait(|| async { s.notes().await.len() == 2 }).await;
}

#[tokio::test]
async fn t9432b_a_user_or_gone_owner_gets_one_needs_you_entry_and_no_note() {
    let s = Scene::start().await;
    let id = s
        .todo(json!({"title": "mine", "kill_on": "1970-01-03"}))
        .await;
    let done = s
        .todo(json!({"title": "closed", "kill_on": "1970-01-03"}))
        .await;
    s.user
        .request("todo.complete", json!({"id": done}))
        .await
        .unwrap();
    s.set_clock(AFTER);
    s.wait(|| async { s.unread(id as u64).await == 1 }).await;
    assert!(s.notes().await.is_empty());
    assert_eq!(s.unread(done).await, 0);
}

#[tokio::test]
async fn t9432c_a_date_ahead_stays_unfired_until_the_clock_reaches_it() {
    let s = Scene::start().await;
    s.todo(json!({"title": "later", "kill_on": "1970-01-10"}))
        .await;
    s.set_clock(AFTER);
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(s.unread(1).await, 0, "a date still ahead stays unfired");
    s.set_clock(11 * DAY_MS);
    s.wait(|| async { s.unread(1).await == 1 }).await;
}
