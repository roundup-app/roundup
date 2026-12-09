//! A9254b: Codex's hook payloads (snake_case JSON on stdin of a `hooks` command), read once where
//! they enter. Vendor facts: codex-cli 0.174.0, 2026-12-09, from payloads recorded in a real
//! session. A Codex Signal carries the first prompt for naming only; CA3's fold leaves Status and
//! Kind untouched.

use serde_json::{Map, Value};

use crate::Seen;

/// An event word or turn id.
const SHORT: usize = 64;
/// The head of the user's text; `name::from_prompt` reads its first words.
const PROMPT: usize = 1024;

fn text<'a>(payload: &'a Value, field: &str) -> Option<&'a str> {
    payload.get(field).and_then(Value::as_str)
}

/// Whether `payload` is one Codex's hook sent: it names its event as `hook_event_name` and carries
/// Codex's `turn_id` (Claude Code carries `prompt_id` instead).
pub(crate) fn owns(payload: &Value) -> bool {
    text(payload, "hook_event_name").is_some() && text(payload, "turn_id").is_some()
}

/// What the supervisor reads from one of Codex's payloads; `None` when it is not one.
pub(crate) fn see(payload: &Value) -> Option<Seen<'_>> {
    if !owns(payload) {
        return None;
    }
    let name = text(payload, "hook_event_name")?;
    Some(Seen {
        name,
        prompt: text(payload, "prompt")
            .filter(|_| name == "UserPromptSubmit")
            .filter(|prompt| !prompt.is_empty()),
        turn_start: name == "UserPromptSubmit",
        session_start: false,
        conversation: None,
        source: None,
        transcript: None,
    })
}

/// `payload` with only the fields the Daemon reads, each cut where its reader cuts it.
pub(crate) fn cut(payload: &Value) -> Value {
    let mut kept = Map::new();
    for (field, max) in [
        ("hook_event_name", SHORT),
        ("turn_id", SHORT),
        ("prompt", PROMPT),
    ] {
        if let Some(value) = text(payload, field) {
            kept.insert(
                field.to_owned(),
                Value::from(value.chars().take(max).collect::<String>()),
            );
        }
    }
    Value::Object(kept)
}
