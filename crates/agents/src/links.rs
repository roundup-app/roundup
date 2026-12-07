//! LH1–LH4: each Agent's link set for its header. At a turn stop an adapter reads the turn text;
//! text that may hold a link runs one model call, and an accepted answer replaces the Agent's
//! set. Vendor-neutral: the adapter owns the transcript and the call.

use async_trait::async_trait;
use contracts::links::{LinkSet, LinksEvent};
use contracts::{Actor, EventData};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use crate::{Shared, claude_code};

/// The one model call: the links the turn text holds, given the Agent's last set.
#[async_trait]
pub trait LinksModel: Send + Sync {
    /// An answer that does not parse as a `LinkSet`, or a call that fails, is an `Err`.
    async fn links(&self, text: &str, last: &LinkSet) -> Result<LinkSet, String>;
}

/// No model: every call fails. The default of a test `Shared`.
#[cfg(test)]
pub(crate) struct Absent;

#[cfg(test)]
#[async_trait]
impl LinksModel for Absent {
    async fn links(&self, _text: &str, _last: &LinkSet) -> Result<LinkSet, String> {
        Err("no model".into())
    }
}

/// LH4: the last set of each Agent, and how far each Agent's transcript has been read.
#[derive(Default)]
pub(crate) struct Links {
    sets: Mutex<HashMap<String, LinkSet>>,
    read: Mutex<HashMap<String, (PathBuf, u64)>>,
}

impl Links {
    pub(crate) fn get(&self, id: &str) -> LinkSet {
        self.sets
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(id)
            .cloned()
            .unwrap_or_default()
    }

    /// The set lives as long as the Agent's record.
    pub(crate) fn forget(&self, id: &str) {
        self.sets
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(id);
        self.read
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(id);
    }

    /// The turn text since this Agent's last stop, and the cursor moved past it.
    fn turn_text(&self, id: &str, path: PathBuf) -> String {
        let mut read = self.read.lock().unwrap_or_else(|e| e.into_inner());
        let from = read
            .get(id)
            .filter(|(known, _)| *known == path)
            .map_or(0, |(_, offset)| *offset);
        let (text, next) = claude_code::links::turn_text(&path, from);
        read.insert(id.to_owned(), (path, next));
        text
    }
}

/// LH17: the most lines `links.log` keeps.
const LOG_LINES: usize = 200;

/// SN3: the cause a line names: the child's first stderr line, never an exit status alone. `None`
/// for an empty cause, which is no failure.
fn named_cause(cause: &str) -> Option<String> {
    let cause = cause.split_whitespace().collect::<Vec<_>>().join(" ");
    if cause.is_empty() {
        return None;
    }
    let status = cause.strip_prefix("exit: ").and_then(|rest| {
        rest.strip_prefix("exit status")
            .or_else(|| rest.strip_prefix("signal"))
    });
    let alone = status.is_some_and(|rest| {
        rest.chars()
            .all(|c| c.is_ascii_digit() || ":()_ ".contains(c) || c.is_ascii_uppercase())
    });
    Some(if alone {
        "no cause: the call exited without output".to_owned()
    } else {
        cause
    })
}

/// The `x<n>` count a line ends with, and the line without it.
fn counted(line: &str) -> (&str, usize) {
    line.rsplit_once(" x")
        .and_then(|(rest, n)| Some((rest, n.parse().ok()?)))
        .unwrap_or((line, 1))
}

/// SN2, SN3: log one failure of `id` as a line of the log at `path`, on stderr too. The same cause
/// as the log's last line, for the same Agent, rewrites that line with a count and the latest time.
pub(crate) fn log_failure(path: &Path, id: &str, name: &str, effect: &str, cause: &str) {
    let Some(cause) = named_cause(cause) else {
        return;
    };
    let now = time::OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap_or_default();
    let body = format!("agent {id} ({name}): {effect}: {cause}");
    let old = std::fs::read_to_string(path).unwrap_or_default();
    let mut lines: Vec<&str> = old.lines().collect();
    let mut count = 1;
    if let Some(last) = lines.last().copied() {
        let (rest, n) = counted(last);
        if rest.split_once(' ').is_some_and(|(_, tail)| tail == body) {
            count = n + 1;
            lines.pop();
        }
    }
    let line = if count > 1 {
        format!("{now} {body} x{count}")
    } else {
        format!("{now} {body}")
    };
    log::warn!("agents: {line}");
    let kept = lines.split_at(lines.len().saturating_sub(LOG_LINES - 1)).1;
    let mut text = kept.join("\n");
    if !text.is_empty() {
        text.push('\n');
    }
    let _ = std::fs::write(path, format!("{text}{line}\n"));
}

impl Shared {
    /// LH1: at an Agent's Stop, read the turn text and, for link-like text, run the call off every
    /// lock. A turn that runs no call, a failed call or an unparsable answer keeps the set and
    /// emits nothing (LH4); the log says why a call failed.
    pub(super) fn read_links(&self, id: &str, payload: &serde_json::Value) {
        let seen = crate::hooks::see(payload);
        let (Some(path), "Stop") = (seen.transcript, seen.name) else {
            return;
        };
        let Some(shared) = self.me.upgrade() else {
            return;
        };
        let id = id.to_owned();
        tokio::spawn(async move {
            let reader = Arc::clone(&shared);
            let name = id.clone();
            let Ok(text) =
                tokio::task::spawn_blocking(move || reader.events.links.turn_text(&name, path))
                    .await
            else {
                return;
            };
            let last = shared.events.links.get(&id);
            let dir = shared.dir_of(&id).await.ok().map(PathBuf::from);
            match claude_code::links::answer(
                &*shared.events.links_model,
                &text,
                &last,
                dir.as_deref(),
            )
            .await
            {
                Ok(None) => {}
                Ok(Some(set)) => {
                    shared
                        .events
                        .links
                        .sets
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .insert(id.clone(), set.clone());
                    shared.bus.emit(
                        Actor::daemon(),
                        EventData::AgentLinks(Box::new(LinksEvent { id, set })),
                    );
                }
                Err(err) => shared.log_links_failure(&id, &err),
            }
        });
    }
}

impl Shared {
    /// LH17: the failed call's time, the Agent's id and name and the cause, on stderr and as a
    /// line of `links.log` in the state directory. None of the turn text is in it.
    pub(crate) fn log_links_failure(&self, id: &str, cause: &str) {
        let name = self.rail().name_or_gone(id).unwrap_or_default();
        log_failure(
            &self.rail_view.data_dir.join("links.log"),
            id,
            &name,
            "its links stay as they were",
            cause,
        );
    }
}
