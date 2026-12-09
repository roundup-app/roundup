//! AY3: agy's hook payloads (camelCase JSON on stdin of a `hooks.json` command), read once where
//! they enter. Vendor facts: agy 1.5.25, 2026-12-07, from payloads recorded in a real session.

use contracts::{Kind, Status};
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
        // AY9: agy has no submit hook; its first model call of a turn says the typed prompt landed.
        prompt: (name == "PreInvocation").then_some(""),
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

/// AY8: whether `payload` says agy took its launch's opening prompt: its first model call or its
/// session start.
pub(crate) fn receipt(payload: &Value) -> bool {
    matches!(
        text(payload, "hookEventName"),
        Some("PreInvocation" | "SessionStart")
    )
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
/// tasks still running leaves the work going; a late `PreInvocation` draining from the Spool
/// while an OSC 7501 prompt holds `needs-you` leaves it open; every other event says nothing.
pub(crate) fn moved(current: Option<Kind>, payload: &Value) -> Option<(Kind, String)> {
    match text(payload, "hookEventName")? {
        "PreInvocation" if current == Some(Kind::NeedsYou) => None,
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

/// AY7: agy 1.5.27 reports permission and `ask_question` prompts via OSC 7501
/// (`state=blocked:kind=permission|question` -> `Kind::NeedsYou`) and clears them with
/// `state=working` (answered) or `state=idle` (cancelled). Startup flashes
/// `state=blocked:kind=auth` while loading credentials and turn completion emits `state=done`
/// beside `Stop`, so only `Permission` and `Question` open `needs-you` and routine program
/// reports outside `NeedsYou` change nothing.
pub(crate) fn program_moved(
    current: Option<Kind>,
    status: Status,
    blocked: Option<terminal::BlockedKind>,
) -> Option<(Kind, String)> {
    match (current, status.kind, blocked) {
        (
            _,
            Kind::NeedsYou,
            Some(terminal::BlockedKind::Permission | terminal::BlockedKind::Question),
        ) => Some((Kind::NeedsYou, status.label)),
        (Some(Kind::NeedsYou), Kind::Working, _) => Some((Kind::Working, "working".to_owned())),
        (Some(Kind::NeedsYou), Kind::Idle | Kind::Done, _) => Some((Kind::Idle, "idle".to_owned())),
        _ => None,
    }
}
