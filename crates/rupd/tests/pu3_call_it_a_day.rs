//! PU3, PU5: `agent.callItADay` asks each live Agent for its note, then stops it, through a real Daemon.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]
#[path = "support/child_run.rs"]
mod child_run;
#[allow(dead_code)]
#[path = "support/door_terminals.rs"]
mod door_terminals;
#[path = "support/rupd_harness.rs"]
mod rupd_harness;

use child_run::{BOUND, Run};
use serde_json::json;

/// The bytes the fake `claude` recorded as typed, decoded.
fn typed(screen: &str) -> String {
    let bytes: Vec<u8> = screen
        .lines()
        .filter_map(|line| line.trim().strip_prefix("BYTE:"))
        .filter_map(|hex| u8::from_str_radix(hex.trim(), 16).ok())
        .collect();
    String::from_utf8_lossy(&bytes).into_owned()
}

async fn asked(run: &Run) -> String {
    let pad = format!("note-{}", run.child);
    tokio::time::timeout(BOUND, async {
        loop {
            let seen = typed(&run.screen().await);
            if seen.contains(&pad) {
                return seen;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap()
}

#[tokio::test]
async fn pu3_every_live_agent_in_the_scope_is_asked_and_then_stopped() {
    let run = Run::start().await;
    let out = run
        .user
        .request("agent.callItADay", json!({"scope": "project"}))
        .await
        .unwrap();
    assert_eq!(out["asked"], json!([run.child]), "{out}");
    asked(&run).await;
    run.user
        .request(
            "pad.create",
            json!({"name": format!("note-{}", run.child), "text": "Next step: go"}),
        )
        .await
        .unwrap();
    tokio::time::timeout(BOUND, async {
        loop {
            let tree = run.user.request("rail.tree", ()).await.unwrap();
            let node = tree
                .as_array()
                .unwrap()
                .iter()
                .find(|n| n["id"] == json!(run.child))
                .unwrap()
                .clone();
            if node["status"]["kind"] == "done" {
                return;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the Agent is stopped once its note is written");
}

#[tokio::test]
async fn pu3_a_scope_with_no_live_agent_does_nothing() {
    let run = Run::start().await;
    run.user
        .request("agent.stop", json!({"id": run.child}))
        .await
        .unwrap();
    let out = run
        .user
        .request("agent.callItADay", json!({"scope": "project"}))
        .await
        .unwrap();
    assert_eq!(out["asked"], json!([]), "{out}");
}

#[test]
fn pu5_the_ask_names_the_two_marks() {
    let ask = agents::note_ask("7");
    let at = |word: &str| {
        ask.find(word)
            .unwrap_or_else(|| panic!("{word} is missing: {ask}"))
    };
    assert!(at("Stopped at") < at("Next step"));
    assert!(at("Next step") < at("Open questions"));
    assert!(at("Open questions") < at("Decisions"));
    assert!(ask.contains("`note-7`") || ask.contains("Pad `note-7`"));
    for word in ["`settled`", "`working`", "owner's own words"] {
        assert!(ask.contains(word), "{word} is missing: {ask}");
    }
}
