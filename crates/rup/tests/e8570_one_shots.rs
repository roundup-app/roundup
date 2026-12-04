//! E8570: every one-shot call of roundup's own has one shared aimock fixture, and an unmatched one names itself.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]
#[path = "e2e/daemon.rs"]
#[allow(dead_code)]
mod daemon;
use daemon::aimock;

use serde_json::{Value, json};
use std::path::Path;

/// E8570: the shared lists name one fixture for each one-shot system prompt in both harnesses.
#[test]
fn e8570_both_harnesses_load_one_shared_set_for_every_one_shot() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let web = std::fs::read_to_string(root.join("apps/desktop/src/testing/realModel.ts")).unwrap();
    let sources = [
        ("stop_judge", "crates/agents/src/claude_code/stop.rs"),
        ("links_call", "crates/agents/src/claude_code/links.rs"),
        ("placement", "crates/agents/src/claude_code/placement.rs"),
        ("readback", "crates/agents/src/explain.rs"),
        ("readback", "crates/agents/src/readback.rs"),
        ("readback", "crates/agents/src/findings.rs"),
        ("note", "crates/agents/src/claude_code/note.rs"),
    ];
    for (name, source) in sources {
        assert!(
            aimock::SHARED.contains(&name),
            "{name} missing from aimock::SHARED"
        );
        assert!(
            web.contains(&format!("\"{name}\"")),
            "{name} missing from the web list"
        );
        let code = std::fs::read_to_string(root.join(source)).unwrap();
        let fixture: Value = serde_json::from_slice(
            &std::fs::read(
                Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join(format!("tests/e2e/fixtures/shared/{name}.json")),
            )
            .unwrap(),
        )
        .unwrap();
        let matches = fixture["fixtures"].as_array().unwrap();
        assert!(
            matches
                .iter()
                .any(|f| code.contains(f["match"]["systemMessage"].as_str().unwrap())),
            "{name} answers no system prompt of {source}"
        );
        for f in matches {
            let call = &f["response"]["toolCalls"][0];
            assert_eq!(call["name"], "StructuredOutput");
            let args: Value = serde_json::from_str(call["arguments"].as_str().unwrap()).unwrap();
            assert!(args.is_object());
            match name {
                "placement" => {
                    let part = &args["parts"][0];
                    assert_eq!(part["kind"], "new", "placement.rs needs minItems 1");
                    assert!(!part["text"].as_str().unwrap().is_empty());
                    assert!(!part["title"].as_str().unwrap().is_empty());
                }
                "readback" => {
                    let text = args["text"].as_str().unwrap();
                    let system = f["match"]["systemMessage"].as_str().unwrap();
                    let body: Value = serde_json::from_str(text).unwrap_or(Value::Null);
                    let keys: &[&str] = if system.starts_with("You read a code change") {
                        &["overview", "diagram", "flows", "modules", "ranks", "risks"]
                    } else if system.starts_with("You compare") {
                        &["gaps"]
                    } else if system.starts_with("You review") {
                        &["findings"]
                    } else {
                        &[]
                    };
                    assert!(!text.trim().is_empty());
                    for key in keys {
                        assert!(body.get(key).is_some(), "{system} needs `{key}`");
                    }
                }
                _ => {}
            }
        }
    }
    assert_eq!(aimock::SHARED.len(), 5);
}

#[test]
fn e8570_an_unmatched_one_shot_names_itself_on_the_first_try() {
    let entry = json!({
        "body": {"messages": [
            {"role": "system", "content": "You place the user's Ask into Workstreams.\nmore"},
            {"role": "user", "content": [{"type": "text", "text": "[structured-output-enforce] You MUST call the StructuredOutput tool"}]},
        ]},
        "response": {"fixture": null, "status": 503},
    });
    let named = aimock::request_kind(&entry);
    assert!(
        named.contains("You place the user's Ask into Workstreams."),
        "{named}"
    );
    assert!(named.contains("[structured-output-enforce]"), "{named}");
    let caught = std::panic::catch_unwind(|| aimock::assert_served(&[entry]));
    assert!(caught.is_err());
}
