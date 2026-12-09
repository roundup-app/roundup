//! AY3: agy's hook payloads (camelCase JSON on stdin of a `hooks.json` command), read once where
//! they enter. Vendor facts: agy 1.5.25, 2026-12-07, from payloads recorded in a real session.

use contracts::Kind;
use serde_json::{Map, Value, json};

use crate::id::is_uuid;
use crate::{Seen, Source};

/// A launch's own acknowledgement of a resume: agy fires no `SessionStart` for `-r`, so the
/// Daemon makes one to stand for it.
const LAUNCH_MARK: &str = "roundupLaunch";
/// An event word, an id or a stop reason.
const SHORT: usize = 64;
/// An error shown whole.
const LABEL: usize = 256;
/// The head of the user's text; `name::from_prompt` reads its first words.
const PROMPT: usize = 1024;

/// Whether `payload` is one agy's hook sent: it names its event as `hookEventName`.
pub(crate) fn owns(payload: &Value) -> bool {
    payload.get("hookEventName").is_some_and(Value::is_string)
}

fn text<'a>(payload: &'a Value, field: &str) -> Option<&'a str> {
    payload.get(field).and_then(Value::as_str)
}

/// What the supervisor reads from one of agy's payloads; `None` when it is not one.
pub(crate) fn see(payload: &Value) -> Option<Seen<'_>> {
    let name = text(payload, "hookEventName")?;
    let resumed = text(payload, LAUNCH_MARK) == Some("resume");
    Some(Seen {
        name,
        prompt: text(payload, "lastUserInput")
            .filter(|_| name == "PreInvocation")
            .filter(|input| !input.is_empty()),
        session_start: name == "SessionStart",
        conversation: text(payload, "conversationId").filter(|id| is_uuid(id)),
        source: Some(if resumed {
            Source::Resume
        } else {
            Source::Other
        }),
        transcript: None,
    })
}

/// The Signal that stands for a resumed launch's `SessionStart`.
pub(crate) fn launch_ack(conversation: &str) -> Value {
    json!({
        "hookEventName": "SessionStart",
        "conversationId": conversation,
        LAUNCH_MARK: "resume",
    })
}

/// `payload` with only the fields the Daemon reads, each cut where its reader cuts it.
pub(crate) fn cut(payload: &Value) -> Value {
    let mut kept = Map::new();
    let head = |field: &str, max: usize| {
        text(payload, field).map(|text| Value::from(text.chars().take(max).collect::<String>()))
    };
    for (field, max) in [
        ("hookEventName", SHORT),
        ("lastUserInput", PROMPT),
        ("conversationId", SHORT),
        ("terminationReason", SHORT),
        (LAUNCH_MARK, SHORT),
        ("error", LABEL),
    ] {
        if let Some(value) = head(field, max) {
            kept.insert(field.to_owned(), value);
        }
    }
    if let Some(idle) = payload.get("fullyIdle").filter(|idle| idle.is_boolean()) {
        kept.insert("fullyIdle".to_owned(), idle.clone());
    }
    Value::Object(kept)
}

/// What one Signal says agy is doing: a model call starts a turn's work, and the `Stop` that ends
/// the loop ends it, in an `error` when agy says it stopped on one. A `Stop` with background
/// tasks still running leaves the work going; every other event says nothing.
pub(crate) fn moved(payload: &Value) -> Option<(Kind, String)> {
    match text(payload, "hookEventName")? {
        "PreInvocation" => Some((Kind::Working, "working".to_owned())),
        "Stop" if payload.get("fullyIdle") == Some(&Value::Bool(false)) => None,
        "Stop" if text(payload, "terminationReason") == Some("ERROR") => {
            let why = text(payload, "error").filter(|why| !why.is_empty());
            Some((Kind::Error, why.unwrap_or("error").to_owned()))
        }
        "Stop" => Some((Kind::Idle, "idle".to_owned())),
        _ => None,
    }
}
