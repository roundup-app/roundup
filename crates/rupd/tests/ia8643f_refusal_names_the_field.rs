//! IA8643f: refusing an unlanded Worktree's removal names the `worktree` field and its values.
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

use child_run::Run;
use rpc::Client;
use serde_json::json;
use std::path::Path;

fn git(dir: &Path, args: &[&str]) {
    let ok = std::process::Command::new("git")
        .current_dir(dir)
        .args(args)
        .status()
        .unwrap()
        .success();
    assert!(ok, "git {args:?}");
}

fn repository(dir: &Path) {
    git(dir, &["init", "-q", "-b", "main"]);
    git(dir, &["add", "-A"]);
    git(
        dir,
        &[
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "commit",
            "-q",
            "-m",
            "seed",
        ],
    );
}

#[tokio::test]
async fn ia8643f_the_refusal_names_the_field_and_its_values() {
    let run = Run::start_with(repository).await;
    run.user
        .request("project.setWorktrees", json!({"on": true, "check": null}))
        .await
        .unwrap();
    let door = run
        .user
        .request(
            "rail.createWorkstream",
            json!({"name":"team","parent":null}),
        )
        .await
        .unwrap();
    let caller = Client::connect(&run.daemon.socket).await.unwrap();
    caller
        .request(
            "daemon.identify",
            json!({"actor":{"kind":"agent","id":door["id"]}}),
        )
        .await
        .unwrap();
    let node = caller
        .request(
            "agent.spawn",
            json!({"name":"builder","cwd":run.dir.path(),"role":"job"}),
        )
        .await
        .unwrap();
    let id = node["id"].as_str().unwrap();
    std::fs::write(
        Path::new(node["worktree"]["path"].as_str().unwrap()).join("loose.txt"),
        "x",
    )
    .unwrap();

    let refusal = run
        .user
        .request("rail.remove", json!({"id": id}))
        .await
        .unwrap_err();

    assert!(
        refusal
            .message
            .contains("\"worktree\": \"discard\" or \"keep\""),
        "{}",
        refusal.message
    );
}
