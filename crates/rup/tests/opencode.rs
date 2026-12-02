//! OA2: an OpenCode Agent starts through the real Daemon on its own launch, with the fake `opencode`
//! recording each launch's arguments, environment and config.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]
#![allow(dead_code)]

#[path = "e2e/daemon.rs"]
mod daemon;

use std::time::{Duration, Instant};

use daemon::start;
use serde_json::{Value, json};

const BOUND: Duration = Duration::from_secs(30);

#[tokio::test]
async fn oa2_an_opencode_agent_starts_through_the_daemon_on_its_own_launch() {
    let scratch = tempfile::tempdir().unwrap();
    let log = scratch.path().join("launches");
    let project = start(&[("FAKE_OPENCODE_LAUNCH_LOG", log.to_str().unwrap())]);
    let client = project.client().await;
    let cwd = project.dir.path().to_string_lossy().into_owned();
    let listed = client.request("models.list", Value::Null).await.unwrap();
    let model = listed["engines"][1]["models"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();

    let node = client
        .request(
            "agent.spawn",
            json!({"cwd": cwd, "engine": "opencode", "model": model, "prompt": "fix it"}),
        )
        .await
        .unwrap();

    let deadline = Instant::now() + BOUND;
    let launch: Value = loop {
        if let Some(line) = std::fs::read_to_string(&log)
            .unwrap_or_default()
            .lines()
            .next()
        {
            break serde_json::from_str(line).unwrap();
        }
        assert!(Instant::now() < deadline, "no launch recorded");
        tokio::time::sleep(Duration::from_millis(20)).await;
    };
    let argv = launch["argv"].as_array().unwrap();
    let project_dir = argv[0].as_str().unwrap();
    assert!(
        std::path::Path::new(project_dir)
            .ends_with(std::path::Path::new(&cwd).file_name().unwrap())
    );
    assert_eq!(argv[1..], [json!("--prompt"), json!("fix it")]);
    assert_eq!(launch["env"]["ROUNDUP_AGENT_ID"], node["id"]);
    let config_dir = launch["env"]["OPENCODE_CONFIG_DIR"].as_str().unwrap();
    assert!(config_dir.ends_with(&format!("agents/{}.opencode", node["id"].as_str().unwrap())));
    assert_eq!(launch["config"]["model"], model);
    assert_eq!(
        launch["config"]["mcp"]["servers"]["roundup"]["enabled"],
        true
    );
}
