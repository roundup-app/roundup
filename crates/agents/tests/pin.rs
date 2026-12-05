//! A8645a: the pin a saved transcript holds.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use agents::claude_code::Launcher;
use serde_json::{Value, json};

const ID: &str = "11111111-1111-1111-1111-111111111111";

struct Conversation {
    _dir: tempfile::TempDir,
    cwd: std::path::PathBuf,
    path: std::path::PathBuf,
    launcher: Launcher,
}

impl Conversation {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let cwd = dir.path().canonicalize().unwrap();
        let project: String = cwd
            .to_string_lossy()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect();
        let path = dir
            .path()
            .join("projects")
            .join(project)
            .join(format!("{ID}.jsonl"));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::File::create(&path).unwrap();
        let launcher = Launcher::new(
            "unused",
            dir.path().join("claude.json"),
            dir.path().join("rup"),
            None,
        );
        Self {
            _dir: dir,
            cwd,
            path,
            launcher,
        }
    }

    fn pin(&self, records: &[Value]) -> Value {
        use std::io::Write;

        let mut file = std::fs::OpenOptions::new()
            .append(true)
            .open(&self.path)
            .unwrap();
        for record in records {
            writeln!(file, "{record}").unwrap();
        }
        serde_json::to_value(self.launcher.read_pin(&self.cwd, ID)).unwrap()
    }
}

fn card(fields: Value) -> Value {
    json!({"type":"assistant", "message":{"content":[{"type":"text", "text":format!("```card\n{fields}\n```")}]}})
}

fn typed(text: &str) -> Value {
    json!({"type":"user", "message":{"content":text}})
}

fn answered(text: &str) -> Value {
    json!({"type":"user", "message":{"content":[{"type":"tool_result", "content":"ok"}]}, "toolUseResult":{"answers":{"Which?":text}}})
}

fn pin(records: &[Value]) -> Value {
    Conversation::new().pin(records)
}

#[test]
fn a8645a_the_pin_holds_facts_draft_and_the_words_of_turns_that_changed_facts() {
    let pin = pin(&[
        typed("  use SQLite, not Postgres\n"),
        answered("the small one"),
        json!({"type":"user", "message":{"content":[{"type":"tool_result", "content":"never words"}]}, "toolUseResult":{"stdout":"never words"}}),
        card(json!({"facts":["SQLite; Postgres lost"], "draft":"the approved draft"})),
        typed("thanks, now run the tests"),
        card(json!({"facts":["SQLite; Postgres lost"]})),
    ]);
    assert_eq!(
        pin,
        json!({
            "facts": ["SQLite; Postgres lost"],
            "draft": "the approved draft",
            "words": ["  use SQLite, not Postgres\n", "the small one"],
            "cut": 0
        })
    );
}

#[test]
fn a8645a_a_card_without_a_draft_gives_a_pin_without_one() {
    let pin = pin(&[typed("go"), card(json!({"facts":["a"]}))]);
    assert_eq!(pin, json!({"facts":["a"], "words":["go"], "cut":0}));
}

#[test]
fn a8645a_words_past_the_cap_cut_the_oldest_and_say_how_many() {
    let at = |len: usize| {
        pin(&[
            typed(&format!("a{}", "b".repeat(len - 1))),
            card(json!({"facts":["f"]})),
        ])
    };
    let whole = at(4000);
    assert_eq!(whole["cut"], 0);
    assert_eq!(whole["words"][0].as_str().unwrap().chars().count(), 4000);
    let over = at(4001);
    assert_eq!(over["cut"], 1);
    assert_eq!(over["words"][0], "b".repeat(4000));
}

#[test]
fn a8645a_a_transcript_with_no_complete_card_gives_no_pin() {
    for ignored in ["```card\n{\"facts\":[\"a\"]}", "```card\nnot JSON\n```"] {
        let assistant =
            json!({"type":"assistant", "message":{"content":[{"type":"text", "text":ignored}]}});
        assert_eq!(pin(&[typed("go"), assistant]), Value::Null, "{ignored}");
    }
    let fence = "```card\n{\"facts\":[\"a\"]}\n```\n";
    assert_eq!(pin(&[typed(fence)]), Value::Null);
}
