//! One Signal's payload, read the same whichever Adapter's hook pushed it: the Adapter that owns
//! the payload's shape reads it, so nothing outside an Adapter probes a payload for a vendor field.

use serde_json::Value;

use crate::{Seen, agy, claude_code, codex, opencode};

/// What the supervisor reads from `payload`.
pub(crate) fn see(payload: &Value) -> Seen<'_> {
    agy::see(payload)
        .or_else(|| codex::see(payload))
        .or_else(|| opencode::see(payload))
        .unwrap_or_else(|| claude_code::see(payload))
}

/// `payload` with only the fields a Daemon reads, each cut where its reader cuts it (A8473m).
pub fn cut_payload(payload: &Value) -> Value {
    if agy::owns(payload) {
        agy::cut(payload)
    } else if codex::owns(payload) {
        codex::cut(payload)
    } else if opencode::owns(payload) {
        opencode::cut(payload)
    } else {
        claude_code::cut::payload(payload)
    }
}
