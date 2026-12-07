//! R8883: a refused first write of an order is written again until it takes, and reported once the
//! tries are spent.

use serde_json::{Value, json};

use crate::common::{Fixture, GATED, star, until_file};
use crate::orders::{full_order, spawn_by};
use crate::steer::signal;

async fn deliveries(f: &Fixture, child: &str) -> Vec<Value> {
    let instructions = f
        .call("agent.instructions", json!({"id": child}))
        .await
        .unwrap();
    instructions["deliveries"].as_array().unwrap().clone()
}

async fn until_state(f: &Fixture, child: &str, state: &str) {
    tokio::time::timeout(std::time::Duration::from_secs(10), async {
        while deliveries(f, child).await[0]["state"] != state {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the delivery reaches its state");
}

async fn spawn_child(f: &Fixture) -> String {
    let parent = f.workstream("team", None).await;
    spawn_by(f, &parent, json!({"order": full_order()}))
        .await
        .unwrap()
        .base
        .id
}

async fn started(f: &Fixture, child: &str) {
    until_file(&f.dir.path().join("ready")).await;
    star(f.dir.path());
    signal(f, child, "SessionStart").await;
}

#[tokio::test]
async fn r8883a_a_refused_first_write_is_retried_and_lands_once() {
    let f = Fixture::running_failing_inbox(GATED, 2);
    let child = spawn_child(&f).await;
    started(&f, &child).await;
    assert_eq!(f.until_inbox(1).await.len(), 1);
    until_state(&f, &child, "submitted").await;
    assert_eq!(f.inbox().len(), 1);
}

#[tokio::test]
async fn r8883b_an_order_refused_after_its_retries_shows_in_the_parents_digest() {
    let f = Fixture::running_failing_inbox(GATED, u32::MAX);
    let child = spawn_child(&f).await;
    started(&f, &child).await;
    until_state(&f, &child, "refused").await;
    let delivery = &deliveries(&f, &child).await[0];
    assert_eq!(delivery["state"], "refused");
    assert!(
        delivery["cause"]
            .as_str()
            .unwrap()
            .contains("inbox write failed")
    );
    assert!(f.inbox().is_empty());
    assert!(
        f.agents.undelivered_prompts()[&child].contains("inbox write failed"),
        "the digest reads the cause from here"
    );
}
