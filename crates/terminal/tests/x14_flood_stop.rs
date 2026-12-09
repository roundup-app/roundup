//! X14: a stop of a flooding Terminal returns without draining a backlog, since the core sends
//! only what the feed has credit for.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![cfg(target_os = "linux")]

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use contracts::terminal::SpawnParams;
use rpc::Bus;
use terminal::Terminals;

#[tokio::test(flavor = "multi_thread")]
async fn x14_stop_of_an_endless_flood_returns_within_one_second() {
    let dir = tempfile::tempdir().unwrap();
    let terminals = Terminals::open(dir.path(), Bus::new()).unwrap();
    let spawned = terminals
        .spawn(SpawnParams {
            cwd: dir.path().to_string_lossy().into_owned(),
            command: Some(vec!["yes".into()]),
            env: BTreeMap::new(),
            unset: Vec::new(),
            cols: 80,
            rows: 24,
            machine: None,
        })
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_secs(1)).await;
    let began = Instant::now();
    terminals.kill(&spawned.id).await.unwrap();
    assert!(
        began.elapsed() < Duration::from_secs(1),
        "{:?}",
        began.elapsed()
    );
}
