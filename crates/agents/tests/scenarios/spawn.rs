//! A4 spawn, and A2, A3, A8 as seen through a real Terminal running a fake `claude`.

use contracts::Kind;
use contracts::agent::NodeKind;
use rpc::code;
use serde_json::{Value, json};

use crate::common::{Fixture, PATIENCE, hold_starts, release, status_of, until_file};

#[tokio::test]
async fn a4_spawn_runs_claude_with_the_agents_settings_and_lists_an_agent() {
    let mut f = Fixture::running("echo \"$@\" > \"$(dirname \"$0\")/argv\"; sleep 30");
    f.changed();
    let node = f.spawn(None, None).await.unwrap();

    assert_eq!(node.kind(), NodeKind::Agent);
    assert!(node.terminal_id().is_some());
    assert_eq!(node.status().map(|s| s.kind), Some(Kind::Working));
    assert_eq!(f.tree().await, std::slice::from_ref(&node));
    assert_eq!(f.changed(), 2, "the starting row, then the started one");

    let argv = until_file(&f.dir.path().join("argv")).await;
    let settings = argv
        .trim()
        .strip_prefix("--settings ")
        .and_then(|rest| rest.split(' ').next())
        .expect("--settings first");
    let settings: Value =
        serde_json::from_str(&std::fs::read_to_string(settings).unwrap()).unwrap();
    assert_eq!(
        shlex::split(
            settings["hooks"]["Stop"][0]["hooks"][0]["command"]
                .as_str()
                .unwrap()
        )
        .unwrap(),
        [
            "ROUNDUP_ATTEMPT=1",
            f.dir.path().join("rup").to_str().unwrap(),
            "signal",
            &node.id,
        ]
    );
    let trusted = f.dir.path().canonicalize().unwrap();
    let config: Value =
        serde_json::from_str(&std::fs::read_to_string(f.dir.path().join("claude.json")).unwrap())
            .unwrap();
    assert_eq!(
        config["projects"][trusted.to_str().unwrap()]["hasTrustDialogAccepted"],
        true
    );
}

#[tokio::test]
async fn a4_spawn_nests_under_a_workstream_and_never_under_an_agent() {
    let f = Fixture::running("sleep 30");
    let workstream = f.workstream("team", None).await;
    let child = f.spawn(Some(&workstream), None).await.unwrap();
    assert_eq!(child.parent.as_deref(), Some(workstream.as_str()));

    let err = f.spawn(Some(&child.id), None).await.unwrap_err();
    assert_eq!(err.code, code::CONFLICT);
    assert_eq!(f.tree().await.len(), 2);
}

#[tokio::test]
async fn a4_a_cwd_outside_the_project_folder_is_refused_and_leaves_nothing() {
    let f = Fixture::running("sleep 30");
    let err = f
        .call(
            "agent.spawn",
            json!({"cwd": "/usr", "prompt": null, "parent": null}),
        )
        .await
        .unwrap_err();
    assert_eq!(err.code, code::INVALID_PARAMS);
    assert!(f.tree().await.is_empty());
    assert!(!f.dir.path().join("claude.json").exists());
}

#[tokio::test]
async fn a4_a_spawn_that_cannot_start_leaves_no_agent_behind() {
    let f = Fixture::running("sleep 30");
    let err = f
        .call(
            "agent.spawn",
            json!({"cwd": "/no/such/dir", "prompt": null, "parent": null}),
        )
        .await
        .unwrap_err();
    assert_eq!(err.code, code::INVALID_PARAMS);
    assert!(f.tree().await.is_empty());
}

#[tokio::test]
async fn a3_a_clean_exit_makes_the_agent_done() {
    let f = Fixture::running("exit 0");
    let node = f.spawn(None, None).await.unwrap();
    let tree = f
        .until(|t| status_of(t, &node.id).kind != Kind::Working)
        .await;
    assert_eq!(status_of(&tree, &node.id).kind, Kind::Done);
}

#[tokio::test]
async fn a3_a_non_zero_exit_makes_the_agent_an_error() {
    let f = Fixture::running("exit 3");
    let node = f.spawn(None, None).await.unwrap();
    let tree = f
        .until(|t| status_of(t, &node.id).kind != Kind::Working)
        .await;
    let status = status_of(&tree, &node.id);
    assert_eq!(
        (status.kind, status.label.as_str()),
        (Kind::Error, "exited 3")
    );
}

#[tokio::test]
async fn a2_a_star_title_from_the_terminal_ends_working() {
    let f = Fixture::running("printf '\\033]0;\\342\\234\\263 Claude Code\\007'; sleep 30");
    let node = f.spawn(None, None).await.unwrap();
    let tree = f
        .until(|t| status_of(t, &node.id).kind != Kind::Working)
        .await;
    assert_eq!(status_of(&tree, &node.id).kind, Kind::Idle);
}

#[tokio::test]
async fn a8_an_agent_whose_terminal_is_gone_comes_back_done() {
    let f = Fixture::running("sleep 30");
    let node = f.spawn(None, None).await.unwrap();
    let tree = f.reopen().tree().await;
    assert_eq!(tree[0].id, node.id);
    assert_eq!(tree[0].status().map(|s| s.kind), Some(Kind::Done));
    assert_eq!(tree[0].terminal_id(), None);
}

#[tokio::test]
async fn a4_a_missing_claude_leaves_no_agent_and_no_settings_file() {
    let f = Fixture::running("sleep 30");
    std::fs::remove_file(f.dir.path().join("fake-claude")).unwrap();
    f.spawn(None, None).await.unwrap_err();
    assert!(f.tree().await.is_empty());
    let left: Vec<_> = std::fs::read_dir(f.dir.path().join("agents"))
        .map(|entries| entries.map(|e| e.unwrap().file_name()).collect())
        .unwrap_or_default();
    assert!(left.is_empty(), "left behind: {left:?}");
}

/// Reads the kernel's PTY size before either draw; no vendor protocol or typed input.
const SIZE_PROGRAM: &str = r#"exec python3 -c '
import os, signal

def draw(marker):
    size = os.get_terminal_size(0)
    print("\033[2J\033[H" + marker + " %d %d pid=%d" % (size.columns, size.lines, os.getpid()), flush=True)

signal.pthread_sigmask(signal.SIG_BLOCK, {signal.SIGWINCH})
draw("first")
while True:
    signal.sigwait({signal.SIGWINCH})
    draw("later")
'"#;

async fn size_report(f: &Fixture, id: &str, marker: &str) -> String {
    let mut output = f.terminals.subscribe_output(id).unwrap();
    tokio::time::timeout(std::time::Duration::from_secs(3), async {
        loop {
            let screen = f.terminals.read_screen(id, None).unwrap();
            let text = screen.lines.join("\n");
            if text.contains(marker) {
                return text;
            }
            assert!(
                output.next().await.is_some(),
                "program closed its PTY: {:?}",
                f.terminals.read_screen(id, None).unwrap().lines
            );
        }
    })
    .await
    .expect("program reports its actual PTY size")
}

#[tokio::test]
async fn u4590_agent_and_door_start_at_supplied_size_before_the_first_draw() {
    for method in ["agent.spawn", "rail.startDoor"] {
        let f = Fixture::running(SIZE_PROGRAM);
        let params = if method == "agent.spawn" {
            json!({"cwd": f.dir.path(), "cols": 113, "rows": 37})
        } else {
            let id = f.workstream("sized", None).await;
            json!({"id": id, "cols": 113, "rows": 37})
        };
        let node = f.call(method, params).await.unwrap();
        let id = node["terminal_id"].as_str().unwrap();
        let original = f.terminals.list().await;
        let first = size_report(&f, id, "first").await;
        assert!(first.contains("first 113 37"), "{method}: {first}");
        let pid = first.split("pid=").nth(1).unwrap().trim();
        f.terminals.resize(id, 97, 31).await.unwrap();
        assert!(
            size_report(&f, id, "later")
                .await
                .contains(&format!("later 97 31 pid={pid}")),
            "{method}"
        );
        assert_eq!(
            f.terminals.list().await[0].incarnation,
            original[0].incarnation
        );
        assert_eq!(f.terminals.list().await.len(), 1);
    }
}

#[tokio::test]
async fn u4590_invalid_launch_size_leaves_no_agent_or_terminal() {
    for method in [
        "agent.spawn",
        "rail.startDoor",
        "terminal.open",
        "agent.run",
    ] {
        let f = Fixture::running(SIZE_PROGRAM);
        let mut params = match method {
            "agent.spawn" => json!({"cwd": f.dir.path()}),
            "rail.startDoor" => json!({"id": f.workstream("sized", None).await}),
            "agent.run" => {
                json!({"id": f.spawn(None, None).await.unwrap().id, "command": ["/bin/sh", "-c", SIZE_PROGRAM]})
            }
            _ => json!({}),
        };
        let before = f.tree().await;
        let terminals = f.terminals.list().await.len();
        for (cols, rows) in [(0, 37), (113, 0), (-1, 37), (113, 65_536)] {
            params["cols"] = json!(cols);
            params["rows"] = json!(rows);
            assert_eq!(
                f.call(method, params.clone()).await.unwrap_err().code,
                rpc::code::INVALID_PARAMS,
                "{method}: {cols}x{rows}"
            );
            assert_eq!(f.tree().await, before);
            assert_eq!(f.terminals.list().await.len(), terminals);
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn u6000e_spawn_held_at_the_worktree_step_already_lists_a_starting_node() {
    let f = std::sync::Arc::new(Fixture::running("sleep 30"));
    let mut events = f.bus.subscribe();
    let config = hold_starts(&f);
    let spawning = {
        let f = std::sync::Arc::clone(&f);
        tokio::spawn(async move { f.spawn(None, None).await })
    };
    let tree = f.until(|t| !t.is_empty()).await;

    assert_eq!(status_of(&tree, &tree[0].id).label, "starting");
    // The row can show before its event arrives: `emit` saves the event before it broadcasts.
    let published = tokio::time::timeout(PATIENCE, async {
        while !matches!(
            events.recv().await.unwrap().data,
            contracts::EventData::RailChanged
        ) {}
    })
    .await;
    let again = std::iter::from_fn(|| events.try_recv().ok())
        .filter(|event| matches!(event.data, contracts::EventData::RailChanged))
        .count();
    // Release before asserting: a failed assertion with the spawn still held would hang the runtime.
    release(config).await;
    assert!(published.is_ok(), "published before the launch steps");
    assert_eq!(again, 0, "published once before the launch steps");
    spawning.await.unwrap().unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn u6000e_a_failed_spawn_leaves_no_starting_node() {
    let f = std::sync::Arc::new(Fixture::running("sleep 30"));
    let config = hold_starts(&f);
    let spawning = {
        let f = std::sync::Arc::clone(&f);
        tokio::spawn(async move { f.spawn(None, None).await })
    };
    f.until(|t| {
        t.iter()
            .any(|n| n.status().is_some_and(|s| s.label == "starting"))
    })
    .await;
    std::fs::remove_file(f.dir.path().join("fake-claude")).unwrap();
    release(config).await;
    spawning.await.unwrap().unwrap_err();

    assert!(f.tree().await.is_empty());
}

#[tokio::test]
async fn lc1_a_corrupt_lean_file_fails_the_start() {
    let f = Fixture::running("sleep 30");
    std::fs::create_dir_all(f.dir.path().join("agents")).unwrap();
    std::fs::write(f.dir.path().join("agents/1.lean.json"), "{").unwrap();

    let err = f.spawn(None, None).await.unwrap_err();

    assert!(err.message.contains("1.lean.json"), "{}", err.message);
    assert!(f.terminals.list().await.is_empty());
}

fn pin_card(facts: &[&str], prompt: &str) -> Vec<Value> {
    let card = format!("```card\n{}\n```", json!({"facts": facts}));
    vec![
        json!({"type":"user", "message":{"content":prompt}}),
        json!({"type":"assistant", "message":{"content":[{"type":"text", "text":card}]}}),
    ]
}

/// Agent `id` has saved a conversation (A21) holding `records`.
async fn saved(f: &Fixture, id: &str, conversation: &str, records: &[Value]) {
    let lines: String = records.iter().map(|r| format!("{r}\n")).collect();
    f.agents
        .place_conversation(f.dir.path(), conversation, lines.as_bytes())
        .unwrap();
    f.session_start(id, conversation, "startup").await.unwrap();
}

fn pin_facts(f: &Fixture, id: &str) -> Vec<Vec<String>> {
    f.agents
        .pin(id)
        .unwrap()
        .map(|pin| pin.parts.into_iter().map(|part| part.facts).collect())
        .unwrap_or_default()
}

const ROOT: &str = "aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa";
const MIDDLE: &str = "bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb";

#[tokio::test]
async fn a8645b_the_child_inherits_the_parents_pin_then_the_parents_card() {
    let f = Fixture::running("sleep 30");
    let root = f.spawn(None, None).await.unwrap().base.id;
    saved(&f, &root, ROOT, &pin_card(&["root fact"], "root words")).await;
    let child = f.spawn_as_agent(&root).await;
    saved(
        &f,
        &child,
        MIDDLE,
        &pin_card(&["child fact"], "child words"),
    )
    .await;
    let grandchild = f.spawn_as_agent(&child).await;

    assert_eq!(pin_facts(&f, &child), [["root fact"]]);
    assert_eq!(pin_facts(&f, &grandchild), [["root fact"], ["child fact"]]);
    let parts = f.agents.pin(&grandchild).unwrap().unwrap().parts;
    assert_eq!(parts[0].words, ["root words"]);
    assert_eq!(parts[1].words, ["child words"]);
}

#[tokio::test]
async fn a8645b_a_contradicting_fact_sits_beside_the_older_one() {
    let f = Fixture::running("sleep 30");
    let root = f.spawn(None, None).await.unwrap().base.id;
    saved(&f, &root, ROOT, &pin_card(&["use A"], "a")).await;
    let child = f.spawn_as_agent(&root).await;
    saved(&f, &child, MIDDLE, &pin_card(&["use B, not A"], "b")).await;
    let grandchild = f.spawn_as_agent(&child).await;

    assert_eq!(
        pin_facts(&f, &grandchild),
        [vec!["use A"], vec!["use B, not A"]]
    );
}

#[tokio::test]
async fn a8645b_a_child_pin_survives_reopen_and_never_changes() {
    let f = Fixture::running("sleep 30");
    let root = f.spawn(None, None).await.unwrap().base.id;
    saved(&f, &root, ROOT, &pin_card(&["root fact"], "root words")).await;
    let child = f.spawn_as_agent(&root).await;
    let before = f.agents.pin(&child).unwrap();
    assert!(before.is_some());

    f.call(
        "agent.setOrder",
        json!({"id": child, "order": {"kind":"work","title":"t","ask":"a","limits":[]}}),
    )
    .await
    .unwrap();
    assert_eq!(f.agents.pin(&child).unwrap(), before);

    let f = f.reopen();
    assert_eq!(f.agents.pin(&child).unwrap(), before);
}

#[tokio::test]
async fn a8645b_nothing_flows_up() {
    let f = Fixture::running("sleep 30");
    let root = f.spawn(None, None).await.unwrap().base.id;
    saved(&f, &root, ROOT, &pin_card(&["root fact"], "root words")).await;
    let child = f.spawn_as_agent(&root).await;
    let row = |tree: Vec<contracts::agent::RailNode>| {
        serde_json::to_value(tree.into_iter().find(|n| n.id == root).unwrap()).unwrap()
    };
    let before = row(f.tree().await);

    saved(
        &f,
        &child,
        MIDDLE,
        &pin_card(&["child fact"], "child words"),
    )
    .await;
    f.spawn_as_agent(&child).await;

    assert_eq!(f.agents.pin(&root).unwrap(), None);
    assert_eq!(row(f.tree().await), before);
}

#[tokio::test]
async fn a8645d_a_user_spawned_agent_has_no_pin() {
    let f = Fixture::running("sleep 30");
    let node = f.spawn(None, None).await.unwrap();
    assert_eq!(f.agents.pin(&node.id).unwrap(), None);
}

#[tokio::test]
async fn a8645d_a_parent_with_no_card_passes_its_inherited_pin_down() {
    let f = Fixture::running("sleep 30");
    let root = f.spawn(None, None).await.unwrap().base.id;
    saved(&f, &root, ROOT, &pin_card(&["root fact"], "root words")).await;
    let child = f.spawn_as_agent(&root).await;
    let plain = [json!({"type":"user", "message":{"content":"just chatting"}})];
    saved(&f, &child, MIDDLE, &plain).await;
    let grandchild = f.spawn_as_agent(&child).await;

    assert_eq!(pin_facts(&f, &grandchild), [["root fact"]]);
}

#[tokio::test]
async fn a8645d_a_parent_with_no_saved_conversation_still_spawns() {
    let f = Fixture::running("sleep 30");
    let root = f.spawn(None, None).await.unwrap().base.id;
    let child = f.spawn_as_agent(&root).await;
    assert_eq!(f.agents.pin(&child).unwrap(), None);
}

#[tokio::test]
async fn a8645d_a_resumed_agent_keeps_its_pin() {
    let f = Fixture::running("sleep 30");
    let root = f.spawn(None, None).await.unwrap().base.id;
    saved(&f, &root, ROOT, &pin_card(&["root fact"], "root words")).await;
    let child = f.spawn_as_agent(&root).await;
    let before = f.agents.pin(&child).unwrap();
    saved(&f, &child, MIDDLE, &pin_card(&["child fact"], "more")).await;
    f.call("agent.stop", json!({"id": child})).await.unwrap();
    let old = f.attempt(&child).await;
    let (resumed, _) = tokio::join!(f.resume(&child), async {
        f.until_attempt_changed(&child, &old).await;
        f.session_start(&child, MIDDLE, "resume").await.unwrap();
    });
    resumed.unwrap();

    assert!(before.is_some());
    assert_eq!(f.agents.pin(&child).unwrap(), before);
}
