use super::ClaudeCode;
use crate::{AgentAdapter, Observation};
use serde_json::json;

fn asked(adapter: &mut ClaudeCode) -> bool {
    adapter.observe(Observation::Tick);
    adapter.commands_asked
}

#[test]
fn hu37_an_empty_list_is_not_asked_again() {
    let mut adapter = ClaudeCode::new(|| 0);
    assert!(!asked(&mut adapter), "a new session has not been asked");
    adapter.observe(Observation::Commands(Vec::new()));
    assert!(
        asked(&mut adapter),
        "an empty answer marks the session asked"
    );
}

#[test]
fn hu37_a_push_or_new_session_asks_again() {
    let mut adapter = ClaudeCode::new(|| 0);
    adapter.observe(Observation::Commands(Vec::new()));
    adapter.observe(Observation::Signal(
        json!({"type": "system", "subtype": "commands_changed", "commands": []}),
    ));
    assert!(!asked(&mut adapter), "a push clears the mark");
    assert!(
        !asked(&mut ClaudeCode::new(|| 0)),
        "a new session starts unmarked"
    );
}
