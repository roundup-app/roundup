//! HU11a: `rupd --ci --run <key>` runs one step of a Todo on a CI runner. Origin is a bare repo
//! on disk, the Extension a fixture on `node`, `claude` a fake in a PTY; no network, no GitHub.
//! HU11b's tests read the outbox the run leaves on that origin.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use contracts::agent::{RailNode, SignalParams};
use rpc::Client;
use serde_json::{Value, json};

const BOUND: Duration = Duration::from_secs(40);
const TITLE: &str = "Mend the sprocket-4471";
const BODY: &str = "Body words quokka-9902";
const TOKEN: &str = "ci-token-5513";
const RUN_ID: &str = "run-4242";

fn git(dir: &Path, args: &[&str]) {
    let done = Command::new("git")
        .args([
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "-c",
            "protocol.file.allow=always",
        ])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(done.status.success(), "git {args:?}: {done:?}");
}

const FIXTURE: &str = r#"import { writeFileSync } from "node:fs";
const at = (file) => new URL(file, import.meta.url);
export function register(on) {
  on("action", { name: "ci.step", label: "Step" }, async ($, { args }) => {
    const todo = await $.todos.get({ id: args.todo.id });
    const pad = await $.pads.read({ name: args.pads[0].name });
    writeFileSync(at("seen.json"), JSON.stringify({ args, todo, pad }));
    await $.agents.spawn({
      cwd: args.project,
      prompt: "Do the step",
    });
  });
}
"#;

struct Run {
    root: tempfile::TempDir,
    runner: PathBuf,
    child: Child,
}

impl Run {
    fn path(&self, name: &str) -> PathBuf {
        self.root.path().join(name)
    }

    fn seen(&self) -> Option<Value> {
        let text = std::fs::read_to_string(self.path("ext/fixture/seen.json")).ok()?;
        serde_json::from_str(&text).ok()
    }

    fn socket(&self) -> PathBuf {
        self.path("rupd.sock")
    }
}

impl Drop for Run {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        if std::thread::panicking() {
            use std::io::Read;
            let mut log = String::new();
            if let Some(mut pipe) = self.child.stderr.take() {
                let _ = pipe.read_to_string(&mut log);
            }
            eprintln!("rupd --ci stderr:\n{log}");
        }
    }
}

/// A bare `origin` holding the run's inbox ref (and a stop ref when `stop`), then `rupd --ci`
/// started in a checkout of it.
fn start(stop: bool, token: bool) -> Run {
    start_with(stop, token, None)
}

/// As `start`, with `script` as the whole of the fake `claude` when given.
fn start_with(stop: bool, token: bool, script: Option<&str>) -> Run {
    let root = tempfile::tempdir().unwrap();
    let base = root.path().canonicalize().unwrap();
    let ext = base.join("ext/fixture");
    std::fs::create_dir_all(&ext).unwrap();
    std::fs::write(
        ext.join("rup-extension.json"),
        json!({ "name": "fixture", "module": "index.mjs", "permissions": ["agents", "todos", "pads"] })
            .to_string(),
    )
    .unwrap();
    std::fs::write(ext.join("index.mjs"), FIXTURE).unwrap();
    let decoy = base.join("ext/decoy");
    std::fs::create_dir_all(&decoy).unwrap();
    std::fs::write(
        decoy.join("rup-extension.json"),
        json!({ "name": "decoy", "module": "index.mjs", "permissions": [] }).to_string(),
    )
    .unwrap();
    std::fs::write(
        decoy.join("index.mjs"),
        "import { writeFileSync } from \"node:fs\";\nexport function register() { writeFileSync(new URL(\"loaded\", import.meta.url), \"x\"); }\n",
    )
    .unwrap();

    let origin = base.join("origin.git");
    git(&base, &["init", "--bare", "-q", origin.to_str().unwrap()]);
    let seed = base.join("seed");
    std::fs::create_dir_all(&seed).unwrap();
    git(&seed, &["init", "-q"]);
    let payload = json!({
        "run_key": "k1", "hold": "h1",
        "todo": { "id": 77, "title": TITLE, "body": BODY, "change": 5 },
        "pads": [{ "name": "plan", "text": "pad text", "revision": 3 }],
        "step": "build", "branch": "hum/todo-77",
        "extension": { "dir": ext, "grants": [] },
        "settings": { "cap": 8 }, "retries": 1
    });
    std::fs::write(seed.join("payload.json"), payload.to_string()).unwrap();
    git(&seed, &["add", "."]);
    git(&seed, &["commit", "-q", "-m", "payload"]);
    git(
        &seed,
        &["remote", "add", "origin", origin.to_str().unwrap()],
    );
    git(
        &seed,
        &["push", "-q", "origin", "HEAD:refs/roundup/inbox/k1"],
    );
    if stop {
        git(
            &seed,
            &["push", "-q", "origin", "HEAD:refs/roundup/stop/h1"],
        );
    }

    let runner = base.join("runner");
    std::fs::create_dir_all(&runner).unwrap();
    git(&runner, &["init", "-q"]);
    git(
        &runner,
        &["remote", "add", "origin", origin.to_str().unwrap()],
    );

    let rupd = PathBuf::from(env!("CARGO_BIN_EXE_rupd"));
    let rup = rupd.with_file_name("rup");
    assert!(rup.is_file(), "cargo build -p rup first");
    let fake = Path::new(env!("CARGO_MANIFEST_DIR")).join("../rup/tests/e2e/fake_claude.py");
    let wrapper = base.join("claude");
    let body = script.map_or_else(
        || {
            format!(
                "#!/bin/sh\nprintf %s \"$CLAUDE_CODE_OAUTH_TOKEN\" > {}\nprintf 'AGENT-SCREEN-8830 '\nexec {} \"$@\"\n",
                base.join("seen-token").display(),
                fake.display()
            )
        },
        |script| format!("#!/bin/sh\n{}\n", script.replace("{FAKE}", &fake.display().to_string())),
    );
    std::fs::write(&wrapper, body).unwrap();
    std::fs::set_permissions(
        &wrapper,
        std::os::unix::fs::PermissionsExt::from_mode(0o755),
    )
    .unwrap();
    let mut command = Command::new(&rupd);
    command
        .args(["--ci", "--run", "k1", "--out"])
        .arg(base.join("out"))
        .current_dir(&runner)
        .env("HOME", base.join("home"))
        .env("GITHUB_RUN_ID", RUN_ID)
        .env("RUPD_SOCKET", base.join("rupd.sock"))
        .env("ROUNDUP_DATA_DIR", base.join("data"))
        .env("ROUNDUP_RUP_BIN", &rup)
        .env("ROUNDUP_CLAUDE_BIN", &wrapper)
        .env("ROUNDUP_SIDECAR_DIR", base.join("unused-sidecar"))
        .env("CLAUDE_CONFIG_DIR", base.join("config"))
        .env("FAKE_CLAUDE_LAUNCH_LOG", base.join("launches"))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if token {
        command.env("CLAUDE_CODE_OAUTH_TOKEN", TOKEN);
    }
    std::fs::create_dir_all(base.join("home")).unwrap();
    let child = command.spawn().unwrap();
    Run {
        root,
        runner,
        child,
    }
}

async fn until<T>(what: &str, mut found: impl FnMut() -> Option<T>) -> T {
    let begun = Instant::now();
    let mut tick = tokio::time::interval(Duration::from_millis(50));
    while begun.elapsed() < BOUND {
        tick.tick().await;
        if let Some(value) = found() {
            return value;
        }
    }
    panic!("timed out waiting for {what}");
}

#[tokio::test]
async fn hu11a_ci_seeds_a_scratch_project_from_the_payload() {
    let run = start(false, true);
    let seen = until("the step to run", || run.seen()).await;
    assert_eq!(seen["todo"]["title"], TITLE);
    assert_eq!(seen["todo"]["body"], BODY);
    assert_eq!(seen["pad"]["text"], "pad text");
    let args = &seen["args"];
    assert_eq!(args["runKey"], "k1");
    assert_eq!(args["hold"], "h1");
    assert_eq!(args["step"], "build");
    assert_eq!(args["branch"], "hum/todo-77");
    assert_eq!(args["retries"], 1);
    assert_eq!(args["settings"], json!({ "cap": 8 }));
    assert_eq!(args["todo"]["change"], 5);
    assert_eq!(args["todo"]["payloadId"], 77);
    assert_eq!(args["pads"], json!([{ "name": "plan", "revision": 3 }]));
    assert!(run.runner.join(".git").is_dir());
}

#[tokio::test]
async fn hu11a_ci_loads_the_named_extension() {
    let run = start(false, true);
    until("the step to run", || run.seen()).await;
    assert!(!run.path("ext/decoy/loaded").exists());
}

#[tokio::test]
async fn hu11a_a_stop_ref_ends_the_run_before_any_step() {
    let mut run = start(true, true);
    let status = until("the run to end", || run.child.try_wait().unwrap()).await;
    assert!(status.success(), "{status:?}");
    assert!(run.seen().is_none());
    assert!(!run.path("launches").exists());
}

#[tokio::test]
async fn hu11a_the_agent_runs_through_the_adapter_with_the_jobs_credential() {
    let run = start(false, true);
    until("the fake claude to start", || {
        run.path("launches").exists().then_some(())
    })
    .await;
    let seen = until("the credential", || {
        std::fs::read_to_string(run.path("seen-token"))
            .ok()
            .filter(|text| !text.is_empty())
    })
    .await;
    assert_eq!(seen, TOKEN);
    let launch = std::fs::read_to_string(run.path("launches")).unwrap();
    assert!(launch.contains("--settings"), "{launch}");
}

/// The fake Agent turns needs-you the way Claude Code's `PermissionRequest` hook does.
async fn needs_you(run: &Run) {
    let client = until("the socket", || {
        let socket = run.socket();
        socket.exists().then_some(socket)
    })
    .await;
    let client = Client::connect(&client).await.unwrap();
    let mut tick = tokio::time::interval(Duration::from_millis(50));
    let node = loop {
        tick.tick().await;
        let tree = client.request("rail.tree", Value::Null).await.unwrap();
        let nodes: Vec<RailNode> = serde_json::from_value(tree).unwrap();
        if let Some(node) = nodes.into_iter().find(|node| node.attempt().is_some()) {
            break node;
        }
    };
    client
        .request(
            "agent.signal",
            serde_json::to_value(SignalParams {
                id: node.id.clone(),
                attempt: node.attempt().unwrap(),
                payload: json!({ "hook_event_name": "PermissionRequest", "tool_name": "Bash", "tool_input": { "command": "ls" } }),
                report: None,
            })
            .unwrap(),
        )
        .await
        .unwrap();
}

#[tokio::test]
async fn hu11a_needs_you_ends_the_step_as_a_question() {
    let mut run = start(false, true);
    until("the step to run", || run.seen()).await;
    needs_you(&run).await;
    let status = until("the run to end", || run.child.try_wait().unwrap()).await;
    assert!(status.success(), "{status:?}");
    let outcome: Value =
        serde_json::from_slice(&std::fs::read(run.path("out/outcome.json")).unwrap()).unwrap();
    assert_eq!(outcome["outcome"], "question");
    assert_eq!(outcome["hold"], "h1");
    assert!(
        outcome["question"]
            .as_str()
            .is_some_and(|text| !text.is_empty())
    );
}

#[tokio::test]
async fn hu11a_the_job_log_holds_no_todo_text_or_agent_output() {
    let mut run = start(false, true);
    until("the step to run", || run.seen()).await;
    needs_you(&run).await;
    until("the run to end", || run.child.try_wait().unwrap()).await;
    let outcome = std::fs::read_to_string(run.path("out/outcome.json")).unwrap();
    let output = run.child.wait_with_output_taken();
    let log = String::from_utf8_lossy(&output.0).into_owned() + &String::from_utf8_lossy(&output.1);
    for secret in [TITLE, BODY, "pad text", "AGENT-SCREEN-8830", TOKEN, "Bash"] {
        assert!(!log.contains(secret), "{secret} in the log:\n{log}");
    }
    assert!(log.contains("k1") && log.contains("build"), "{log}");
    assert!(outcome.contains("question"));
}

trait Taken {
    fn wait_with_output_taken(&mut self) -> (Vec<u8>, Vec<u8>);
}

impl Taken for Child {
    fn wait_with_output_taken(&mut self) -> (Vec<u8>, Vec<u8>) {
        use std::io::Read;
        let (mut out, mut err) = (Vec::new(), Vec::new());
        self.stdout.take().unwrap().read_to_end(&mut out).unwrap();
        self.stderr.take().unwrap().read_to_end(&mut err).unwrap();
        (out, err)
    }
}

/// The fake step changes the Todo and a Pad, then the Agent needs the user.
async fn effects_then_question(run: &mut Run) {
    let seen = until("the step to run", || run.seen()).await;
    let todo = seen["args"]["todo"]["id"].clone();
    let socket = until("the socket", || {
        let socket = run.socket();
        socket.exists().then_some(socket)
    })
    .await;
    let client = Client::connect(&socket).await.unwrap();
    client
        .request("todo.update", json!({ "id": todo, "body": "new body" }))
        .await
        .unwrap();
    client
        .request("pad.write", json!({ "name": "plan", "text": "new plan" }))
        .await
        .unwrap();
    needs_you(run).await;
    until("the run to end", || run.child.try_wait().unwrap()).await;
}

/// The one Agent's lane on origin: its ref name and its reports.
fn outbox(run: &Run) -> (String, Vec<Value>) {
    let origin = run.path("origin.git");
    let refs = Command::new("git")
        .args(["for-each-ref", "--format=%(refname)", "refs/roundup/runs/"])
        .current_dir(&origin)
        .output()
        .unwrap();
    let refs = String::from_utf8(refs.stdout).unwrap();
    let name = refs.trim().to_owned();
    assert_eq!(refs.lines().count(), 1, "{refs}");
    let shown = Command::new("git")
        .args(["show", &format!("{name}:reports.jsonl")])
        .current_dir(&origin)
        .output()
        .unwrap();
    assert!(shown.status.success(), "{shown:?}");
    let reports = String::from_utf8(shown.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    (name, reports)
}

fn types(reports: &[Value]) -> Vec<&str> {
    reports
        .iter()
        .map(|report| report["kind"]["type"].as_str().unwrap())
        .collect()
}

#[tokio::test]
async fn hu11b_each_report_carries_its_hold_id_report_id_and_kind() {
    let mut run = start(false, true);
    effects_then_question(&mut run).await;
    let (name, reports) = outbox(&run);
    let lane = name.strip_prefix("refs/roundup/runs/").unwrap();
    let kinds = types(&reports);
    let at = |kind: &str| kinds.iter().position(|found| *found == kind).unwrap();
    assert!(kinds.contains(&"status"), "{kinds:?}");
    assert!(at("todo_write") < at("pad_write"), "{kinds:?}");
    assert_eq!(kinds.last(), Some(&"question"));
    assert_eq!(kinds.iter().filter(|kind| **kind == "question").count(), 1);
    for (at, report) in reports.iter().enumerate() {
        assert_eq!(report["report"], format!("{lane}:{}", at + 1));
    }
    let todo = &reports[at("todo_write")]["kind"];
    assert_eq!(
        (todo["todo"].clone(), todo["change"].clone()),
        (json!(77), json!(5))
    );
    assert_eq!(todo["body"], "new body");
    let pad = &reports[at("pad_write")]["kind"];
    assert_eq!(
        (pad["name"].clone(), pad["revision"].clone()),
        (json!("plan"), json!(3))
    );
    assert_eq!(pad["text"], "new plan");
}

#[tokio::test]
async fn hu11b_the_first_report_carries_the_run_id() {
    let mut run = start(false, true);
    effects_then_question(&mut run).await;
    let (_, reports) = outbox(&run);
    assert_eq!(reports[0]["run"], RUN_ID);
    assert!(
        reports[1..]
            .iter()
            .all(|report| report.get("run").is_none())
    );
}

#[tokio::test]
async fn hu11b_the_outbox_is_pushed_to_the_runs_ref() {
    let mut run = start(false, true);
    effects_then_question(&mut run).await;
    let (name, reports) = outbox(&run);
    assert!(name.starts_with("refs/roundup/runs/k1/"), "{name}");
    assert!(!reports.is_empty());
}

#[tokio::test]
async fn hu11b_a_report_names_its_hold_so_an_ended_hold_can_be_refused() {
    let mut run = start(false, true);
    effects_then_question(&mut run).await;
    let (_, reports) = outbox(&run);
    assert!(reports.iter().all(|report| report["hold"] == "h1"));
}

/// The usual fake runs beside a script that prints 50 marks, one every 0.2 s; its title escape
/// still opens the gate, so its output stays. The runtime probe (`plugin test`) runs
/// the fake alone: the marks are the Agent's, and a probe that waits them out takes 10 s, longer
/// than the step's own call bound.
const MARKS: &str = "case \"$1\" in plugin) exec {FAKE} \"$@\";; esac; {FAKE} \"$@\" <&0 & i=0; while [ $i -lt 50 ]; do printf 'M%03d-' $i; i=$((i+1)); sleep 0.2; done; wait";

fn marks() -> Vec<u8> {
    (0..50)
        .flat_map(|i| format!("M{i:03}-").into_bytes())
        .collect()
}

/// The marks among `bytes`, in the order they came.
fn marks_in(bytes: &[u8]) -> Vec<u8> {
    bytes
        .windows(5)
        .filter(|w| w[0] == b'M' && w[1..4].iter().all(u8::is_ascii_digit) && w[4] == b'-')
        .flatten()
        .copied()
        .collect()
}

#[tokio::test]
async fn hu16_raw_bytes_go_to_the_outbox_in_stamped_chunks() {
    let mut run = start_with(false, true, Some(MARKS));
    let began = u64::try_from(provenance::now_ms()).unwrap();
    until("the step to run", || run.seen()).await;
    tokio::time::sleep(Duration::from_secs(11)).await;
    needs_you(&run).await;
    until("the run to end", || run.child.try_wait().unwrap()).await;
    let (_, reports) = outbox(&run);
    let chunks: Vec<(u64, Vec<u8>)> = reports
        .iter()
        .filter(|report| report["kind"]["type"] == "terminal")
        .map(|report| {
            let kind = &report["kind"];
            let bytes = STANDARD.decode(kind["bytes"].as_str().unwrap()).unwrap();
            (kind["at"].as_u64().unwrap(), bytes)
        })
        .collect();
    let joined: Vec<u8> = chunks.iter().flat_map(|(_, bytes)| bytes.clone()).collect();
    assert_eq!(marks_in(&joined), marks());
    assert!(chunks.len() >= 3, "{} chunks", chunks.len());
    for pair in chunks.windows(2) {
        let gap = pair[1].0.saturating_sub(pair[0].0);
        assert!((1..=4500).contains(&gap), "chunks {gap} ms apart");
    }
    assert!(chunks.iter().all(|(at, _)| *at >= began));
}

#[tokio::test]
async fn hu16_the_job_log_holds_none_of_the_bytes() {
    let mut run = start_with(false, true, Some(MARKS));
    until("the step to run", || run.seen()).await;
    tokio::time::sleep(Duration::from_secs(11)).await;
    needs_you(&run).await;
    until("the run to end", || run.child.try_wait().unwrap()).await;
    let (out, err) = run.child.wait_with_output_taken();
    let log = String::from_utf8_lossy(&out).into_owned() + &String::from_utf8_lossy(&err);
    assert!(!log.contains("M000-") && !log.contains("M049-"), "{log}");
}
