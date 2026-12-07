//! RT8881b: a hook storm reaches a client as the rows that moved, never as a reason to re-read the Rail.
use std::time::Duration;

use contracts::EventData;
use contracts::agent::RailNode;
use serde_json::{Value, json};
use tokio::sync::broadcast::error::RecvError;

use crate::dcl5_tests::{Run, call};
use crate::workstream_state::told_of;

async fn tree(run: &Run) -> Vec<RailNode> {
    serde_json::from_value(call(&run.daemon, "rail.tree", Value::Null).await).unwrap()
}

fn rail_tree_calls() -> u64 {
    rpc::busy::snapshot()
        .into_iter()
        .find(|row| row.name == "rail.tree")
        .map_or(0, |row| row.calls)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rt8881b_a_hook_storm_makes_no_rail_tree_call_beyond_the_start() {
    let run = Run::start_wired().await;
    let mut ids = Vec::new();
    for n in 0..10 {
        ids.push(run.spawn(&format!("a{n}")).await);
    }
    let door = run.door.clone();
    run.signal(&door, "Stop").await;
    let mut client = tree(&run).await;
    let attempts: Vec<Value> = ids
        .iter()
        .map(|id| {
            serde_json::to_value(client.iter().find(|n| &n.id == id).unwrap()).unwrap()["attempt"]
                .clone()
        })
        .collect();
    let mut events = run.daemon.bus.subscribe();
    let trees_before = rail_tree_calls();
    let storm = async {
        for n in 0..1000 {
            let hook = if n / 10 % 2 == 0 {
                "UserPromptSubmit"
            } else {
                "Stop"
            };
            call(
                &run.daemon,
                "agent.signal",
                json!({"id":ids[n % 10],"attempt":attempts[n % 10],"payload":{"hook_event_name":hook}}),
            )
            .await;
            if n % 10 == 9 {
                tokio::task::yield_now().await;
            }
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    };
    tokio::pin!(storm);
    let (mut reads, mut moved, mut resyncs) = (0, 0, 0);
    loop {
        let event = tokio::select! {
            () = &mut storm => break,
            event = events.recv() => event,
        };
        match event.map(|event| event.data) {
            Ok(EventData::RailChanged) => reads += 1,
            Ok(EventData::RailNodesChanged(rows)) => {
                moved += rows.len();
                for row in rows {
                    let at = client.iter().position(|node| node.id == row.id).unwrap();
                    client[at] = row;
                }
            }
            Err(RecvError::Lagged(_)) => {
                resyncs += 1;
                client = tree(&run).await;
            }
            _ => {}
        }
    }
    assert_eq!(
        reads, 0,
        "an event made a client read the whole Rail {reads} times"
    );
    assert!(resyncs <= 1, "{resyncs} resyncs");
    let trees = rail_tree_calls() - trees_before;
    assert!(
        trees <= resyncs,
        "the storm made {trees} rail.tree calls for {resyncs} resyncs"
    );
    assert!(
        moved > 0,
        "the storm moved no derived value, so it proves nothing"
    );
    assert_eq!(told_of(&client), told_of(&tree(&run).await));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rt8881b_a_lag_resyncs_once() {
    let run = Run::start_wired().await;
    let id = run.spawn("a").await;
    let mut client = tree(&run).await;
    let attempt =
        serde_json::to_value(client.iter().find(|n| n.id == id).unwrap()).unwrap()["attempt"]
            .clone();
    let mut events = run.daemon.bus.subscribe();
    for n in 0..5000 {
        let hook = if n / 2 % 2 == 0 {
            "UserPromptSubmit"
        } else {
            "Stop"
        };
        let payload = json!({"hook_event_name":hook});
        call(
            &run.daemon,
            "agent.signal",
            json!({"id":id,"attempt":attempt,"payload":payload}),
        )
        .await;
    }
    let before = rpc::busy::snapshot()
        .into_iter()
        .find(|row| row.name == "rail.tree")
        .map_or(0, |row| row.calls);
    let mut resyncs = 0;
    loop {
        match events.try_recv() {
            Ok(event) => {
                if let EventData::RailNodesChanged(rows) = event.data {
                    for row in rows {
                        let at = client.iter().position(|node| node.id == row.id).unwrap();
                        client[at] = row;
                    }
                }
            }
            Err(tokio::sync::broadcast::error::TryRecvError::Lagged(_)) => {
                resyncs += 1;
                client = tree(&run).await;
            }
            Err(_) => break,
        }
    }
    let after = rpc::busy::snapshot()
        .into_iter()
        .find(|row| row.name == "rail.tree")
        .map_or(0, |row| row.calls);
    assert_eq!(resyncs, 1, "a lag that dropped events resyncs once");
    assert_eq!(after - before, resyncs, "the resync is one rail.tree call");
    assert_eq!(told_of(&client), told_of(&tree(&run).await));
}

/// The bytes one `agent.signal` allocates beside `agents` Agents and `workstreams` more Workstreams.
async fn signal_bytes(agents: usize, workstreams: usize) -> u64 {
    let run = Run::start_wired().await;
    let mut ids = Vec::new();
    for n in 0..agents {
        ids.push(run.spawn(&format!("a{n}")).await);
    }
    for n in 0..workstreams {
        call(
            &run.daemon,
            "rail.createWorkstream",
            json!({"name": format!("w{n}")}),
        )
        .await;
    }
    let attempt = serde_json::to_value(tree(&run).await.iter().find(|n| n.id == ids[0]).unwrap())
        .unwrap()["attempt"]
        .clone();
    let request = json!({"id":1,"method":"agent.signal","params":{"id":ids[0],"attempt":attempt,"payload":{"hook_event_name":"Stop"}}}).to_string();
    let _ = crate::tests::ask(&run.daemon, &request).await;
    let daemon = std::sync::Arc::new(run.daemon);
    let measured = daemon.clone();
    tokio::task::spawn_blocking(move || {
        crate::oc8734_tests::allocated(async move {
            let _ = crate::tests::ask(&measured, &request).await;
        })
    })
    .await
    .unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rt8881c_a_hook_signal_costs_the_same_at_100x_the_rail() {
    let (small, big) = (signal_bytes(2, 3).await, signal_bytes(20, 300).await);
    assert!(big < 1_000_000, "a signal allocated {big} bytes at 100x");
    assert!(
        big <= small * 11 / 10,
        "a signal allocated {small} bytes at 1x and {big} at 100x"
    );
}
