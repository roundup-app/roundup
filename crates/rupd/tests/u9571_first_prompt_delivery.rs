//! U9571a–U9571d through a real Daemon: a spawned child's first prompt reaches an idle input, a
//! silent child is not `working` for good, seven spawns each deliver, and a vendor question holds
//! the prompt until it is answered. The fake `claude` listens on its messaging socket but takes
//! no turn from a note, as a real idle Claude Code does, and fires no `Stop` at start.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]
#[path = "support/rupd_harness.rs"]
mod rupd_harness;

#[path = "support/child_run.rs"]
mod child_run;

use std::path::Path;
use std::time::Duration;

use child_run::{BOUND, Run};
use serde_json::{Value, json};

/// The fake of `child_run.rs` as an idle Claude Code is: a note is recorded and read by no turn,
/// no `Stop` fires at start, and `SessionStart` waits for the file `hold-session-start` to go.
fn idle_claude(project: &Path) {
    let path = project.join("claude");
    let fake = std::fs::read_to_string(&path).unwrap();
    let fake = fake
        .replace(
            "        hook('PostToolUse', {'transcript_path': transcript})\n        hook('Stop', {'transcript_path': transcript})\n",
            "",
        )
        .replace("hook('Stop', {})\nprint('READY', flush=True)", "print('READY', flush=True)")
        .replace(
            "    if data == b'\\r' and (os.path.isfile('order-submit')):",
            "    if os.path.isfile('swallow'): pending = b''\n    if data == b'\\r' and (os.path.isfile('order-submit')):",
        )
        .replace(
            "        print('SUBMITTED', flush=True)",
            "        open('submitted-' + agent + '.log', 'a').write(text.replace('\\n', ' ') + '\\n')\n        print('SUBMITTED', flush=True)",
        )
        .replace(
            "if not os.path.isfile('missing-session-start'):",
            "if os.path.isfile('question'):\n    print('Do you trust this directory? (y/n)', flush=True)\n    while os.path.isfile('question'): time.sleep(0.02)\nif not os.path.isfile('missing-session-start'):",
        )
        .replace(
            "print('\\033]0;✳ Ready\\007', flush=True)\nsettings",
            "if not os.path.isfile('missing-session-start'): print('\\033]0;✳ Ready\\007', flush=True)\nsettings",
        );
    std::fs::write(path, fake).unwrap();
    std::fs::write(project.join("order-submit"), "").unwrap();
    std::fs::write(project.join("first-note-grace-ms"), "200").unwrap();
}

async fn run(prepare: impl FnOnce(&Path)) -> Run {
    Run::start_with(|project| {
        idle_claude(project);
        prepare(project);
    })
    .await
}

async fn spawn(run: &Run, name: &str, prompt: &str) -> Value {
    run.user
        .request(
            "agent.spawn",
            json!({"name":name,"cwd":run.dir.path(),"prompt":prompt}),
        )
        .await
        .unwrap()
}

async fn screen(run: &Run, node: &Value) -> String {
    run.user
        .request("terminal.read", json!({"id":node["terminal_id"],"after":0}))
        .await
        .unwrap()["text"]
        .as_str()
        .unwrap()
        .to_owned()
}

fn submitted(run: &Run, node: &Value) -> Vec<String> {
    let path = run
        .dir
        .path()
        .join(format!("submitted-{}.log", node["id"].as_str().unwrap()));
    std::fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect()
}

async fn until_submitted(run: &Run, node: &Value, turns: usize) {
    if tokio::time::timeout(BOUND, async {
        let mut ticker = tokio::time::interval(Duration::from_millis(20));
        while submitted(run, node).len() < turns {
            ticker.tick().await;
        }
    })
    .await
    .is_err()
    {
        panic!(
            "fewer than {turns} turns; submitted {:?}; status {}; delivery {}",
            submitted(run, node),
            status(run, node).await,
            delivery(run, node).await
        );
    }
}

async fn until_screen(run: &Run, node: &Value, wanted: &str) {
    if tokio::time::timeout(BOUND, async {
        let mut ticker = tokio::time::interval(Duration::from_millis(20));
        while !screen(run, node).await.contains(wanted) {
            ticker.tick().await;
        }
    })
    .await
    .is_err()
    {
        panic!(
            "never showed {wanted}; screen tail: {:?}; status {}; delivery {}",
            {
                let text = screen(run, node).await;
                text.chars()
                    .rev()
                    .take(400)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect::<String>()
            },
            status(run, node).await,
            delivery(run, node).await
        );
    }
}

async fn status(run: &Run, node: &Value) -> Value {
    let tree = run.user.request("rail.tree", ()).await.unwrap();
    tree.as_array()
        .unwrap()
        .iter()
        .find(|n| n["id"] == node["id"])
        .unwrap()["status"]
        .clone()
}

async fn delivery(run: &Run, node: &Value) -> Value {
    run.user
        .request("agent.instructions", json!({"id":node["id"]}))
        .await
        .unwrap()["deliveries"][0]
        .clone()
}

async fn until_delivery_leaves_prepared(run: &Run, node: &Value) {
    tokio::time::timeout(BOUND, async {
        let mut ticker = tokio::time::interval(Duration::from_millis(20));
        while delivery(run, node).await["state"] == "prepared" {
            ticker.tick().await;
        }
    })
    .await
    .unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn u9571a_an_idle_child_starts_a_turn_from_its_first_prompt() {
    let run = run(|_| {}).await;
    let node = spawn(&run, "idle", "Do the thing").await;
    until_submitted(&run, &node, 1).await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    let turns = submitted(&run, &node);
    assert_eq!(turns.len(), 1);
    assert!(turns[0].contains("Do the thing"));
    assert_eq!(delivery(&run, &node).await["state"], "submitted");
}

#[tokio::test(flavor = "multi_thread")]
async fn u9571b_a_silent_starting_child_becomes_idle_after_the_bound() {
    let run = run(|project| {
        std::fs::write(project.join("first-prompt-bound-ms"), "600").unwrap();
    })
    .await;
    std::fs::write(run.dir.path().join("missing-session-start"), "").unwrap();
    std::fs::write(run.dir.path().join("swallow"), "").unwrap();
    let node = spawn(&run, "silent", "Do the thing").await;
    assert_eq!(status(&run, &node).await["label"], "starting");
    tokio::time::timeout(BOUND, async {
        let mut ticker = tokio::time::interval(Duration::from_millis(20));
        while status(&run, &node).await["kind"] != "idle" {
            ticker.tick().await;
        }
    })
    .await
    .unwrap();
    until_delivery_leaves_prepared(&run, &node).await;
    assert_eq!(delivery(&run, &node).await["state"], "uncertain");
}

#[tokio::test(flavor = "multi_thread")]
async fn u9571b_agent_prompt_reaches_a_child_that_was_silent() {
    let run = run(|project| {
        std::fs::write(project.join("first-prompt-bound-ms"), "600").unwrap();
    })
    .await;
    std::fs::write(run.dir.path().join("missing-session-start"), "").unwrap();
    std::fs::write(run.dir.path().join("swallow"), "").unwrap();
    let node = spawn(&run, "silent", "Do the thing").await;
    until_delivery_leaves_prepared(&run, &node).await;
    std::fs::remove_file(run.dir.path().join("swallow")).unwrap();
    run.user
        .request(
            "agent.prompt",
            json!({"id":node["id"],"text":"again please"}),
        )
        .await
        .unwrap();
    until_submitted(&run, &node, 1).await;
    assert!(submitted(&run, &node)[0].contains("again please"));
}

#[tokio::test(flavor = "multi_thread")]
async fn u9571c_seven_spawns_in_a_row_each_deliver_their_first_prompt() {
    let run = run(|_| {}).await;
    let mut nodes = Vec::new();
    for n in 0..7 {
        nodes.push(spawn(&run, &format!("kid{n}"), &format!("prompt number {n}")).await);
    }
    for (n, node) in nodes.iter().enumerate() {
        until_submitted(&run, node, 1).await;
        let turns = submitted(&run, node);
        assert_eq!(turns.len(), 1);
        assert!(turns[0].contains(&format!("prompt number {n}")));
        assert_eq!(delivery(&run, node).await["state"], "submitted");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn u9571d_a_prompt_held_behind_a_vendor_question_is_delivered_after_it_is_answered() {
    let run = run(|_| {}).await;
    std::fs::write(run.dir.path().join("question"), "").unwrap();
    let node = spawn(&run, "asked", "Do the thing").await;
    until_screen(&run, &node, "Do you trust this directory").await;
    tokio::time::sleep(Duration::from_millis(700)).await;
    assert!(submitted(&run, &node).is_empty());
    std::fs::remove_file(run.dir.path().join("question")).unwrap();
    until_submitted(&run, &node, 1).await;
}
