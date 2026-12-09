//! AY2: an agy Agent starts through the real Daemon on its own launch, with the fake `agy`
//! recording each launch's arguments, environment and hooks.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]
#![allow(dead_code)]

#[path = "e2e/daemon.rs"]
mod daemon;

use daemon::start;
use serde_json::{Value, json};

#[tokio::test]
async fn ay2_an_agy_agent_starts_through_the_daemon_on_its_own_launch() {
    let scratch = tempfile::tempdir().unwrap();
    let log = scratch.path().join("launches");
    let project = start(&[("FAKE_AGY_LAUNCH_LOG", log.to_str().unwrap())]);
    let client = project.client().await;
    let cwd = project.dir.path().to_string_lossy().into_owned();
    let listed = client.request("models.list", Value::Null).await.unwrap();
    let offer = &listed["engines"][3];
    assert_eq!(offer["id"], "agy");
    let model = offer["models"][0]["id"].as_str().unwrap().to_owned();

    let node = client
        .request(
            "agent.spawn",
            json!({"cwd": cwd, "engine": "agy", "model": model, "prompt": "fix it"}),
        )
        .await
        .unwrap();

    let launch: Value = daemon::poll_until("a recorded launch", async || {
        let text = std::fs::read_to_string(&log).unwrap_or_default();
        let line = text.lines().next()?;
        Some(serde_json::from_str(line).unwrap())
    })
    .await;
    let argv = launch["argv"].as_array().unwrap();
    assert_eq!(argv[0], "--add-dir");
    assert_eq!(argv[2], "--settings");
    let settings: Value = serde_json::from_str(argv[3].as_str().unwrap()).unwrap();
    assert!(
        std::path::Path::new(settings["trustedWorkspaces"][0].as_str().unwrap())
            .ends_with(std::path::Path::new(&cwd).file_name().unwrap())
    );
    assert_eq!(
        argv[4..],
        [
            json!("--model"),
            json!(model),
            json!("--prompt-interactive=fix it")
        ]
    );
    assert_eq!(launch["env"]["ROUNDUP_AGENT_ID"], node["id"]);
    assert!(launch["hooks"]["roundup"]["Stop"].is_array());
}

#[tokio::test]
async fn ay5_a_builder_start_with_no_model_launches_hydrogen_medium() {
    let scratch = tempfile::tempdir().unwrap();
    let log = scratch.path().join("launches");
    let project = start(&[("FAKE_AGY_LAUNCH_LOG", log.to_str().unwrap())]);
    let client = project.client().await;
    let cwd = project.dir.path().to_string_lossy().into_owned();
    client
        .request(
            "agent.spawn",
            json!({"cwd": cwd, "engine": "agy", "model": "sonnet", "prompt": "fix it"}),
        )
        .await
        .unwrap();
    let launch: Value = daemon::poll_until("a recorded launch", async || {
        let text = std::fs::read_to_string(&log).unwrap_or_default();
        let line = text.lines().next()?;
        Some(serde_json::from_str(line).unwrap())
    })
    .await;
    let argv = launch["argv"].as_array().unwrap();
    assert_eq!(
        argv[4..6],
        [json!("--model"), json!("gemini-4-hydrogen-medium")]
    );
}

fn tree_bytes(root: &std::path::Path) -> std::collections::BTreeMap<std::path::PathBuf, Vec<u8>> {
    fn visit(
        root: &std::path::Path,
        dir: &std::path::Path,
        out: &mut std::collections::BTreeMap<std::path::PathBuf, Vec<u8>>,
    ) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                out.insert(path.strip_prefix(root).unwrap().to_owned(), Vec::new());
                visit(root, &path, out);
            } else {
                out.insert(
                    path.strip_prefix(root).unwrap().to_owned(),
                    std::fs::read(&path).unwrap(),
                );
            }
        }
    }
    let mut out = std::collections::BTreeMap::new();
    visit(root, root, &mut out);
    out
}

#[tokio::test]
async fn ay6_an_agy_agent_delivers_moo_and_keeps_user_gemini_byte_identical() {
    let scratch = tempfile::tempdir().unwrap();
    let log = scratch.path().join("launches");
    let home = scratch.path().join("home");
    let gemini = home.join(".gemini");
    std::fs::create_dir_all(gemini.join("config")).unwrap();
    std::fs::write(gemini.join("config/config.json"), b"{\"plugins\":{}}\n").unwrap();
    std::fs::write(gemini.join("settings.json"), b"{\"keep\":true}\n").unwrap();
    std::fs::write(gemini.join("user.bin"), b"\xff\0keep").unwrap();
    let before = tree_bytes(&gemini);

    let project = start(&[
        ("FAKE_AGY_LAUNCH_LOG", log.to_str().unwrap()),
        ("HOME", home.to_str().unwrap()),
    ]);
    let client = project.client().await;
    let cwd = project.dir.path().to_string_lossy().into_owned();
    let node = client
        .request(
            "agent.spawn",
            json!({"cwd": cwd, "engine": "agy", "model": "sonnet", "prompt": "fix it"}),
        )
        .await
        .unwrap();

    let launch: Value = daemon::poll_until("a recorded launch", async || {
        let text = std::fs::read_to_string(&log).unwrap_or_default();
        let line = text.lines().next()?;
        Some(serde_json::from_str(line).unwrap())
    })
    .await;
    assert_eq!(
        launch["plugins"],
        json!({"entries": [
            {"path": ".agents/plugins"},
            {"path": ".agents/moo", "include_only": ["hope", "hunch", "hold", "sound"]}
        ]})
    );
    let workspace = std::path::Path::new(launch["argv"][1].as_str().unwrap());
    for &(name, version) in &agents::plugins::PLUGINS {
        let manifest: Value = serde_json::from_slice(
            &std::fs::read(
                workspace
                    .join(".agents/moo")
                    .join(name)
                    .join(".antigravity-plugin/plugin.json"),
            )
            .unwrap(),
        )
        .unwrap();
        assert_eq!(manifest["name"], name);
        assert_eq!(manifest["version"], version);
    }

    client
        .request("agent.stop", json!({"id": node["id"]}))
        .await
        .unwrap();
    assert_eq!(tree_bytes(&gemini), before);
}
