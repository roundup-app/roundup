//! RO1, RO2: each saved conversation's overview, read once and then only from what was
//! appended. A caller of `rail.tree` reads the cache; a task of its own fills it.

use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime};

use contracts::agent::{ContextPart, ConversationCard, ConversationOverview};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::Arc;

use super::Launcher;

/// TR8929e: a read time as the contract carries it, in seconds since the Unix epoch.
pub(super) fn epoch_secs(time: SystemTime) -> u64 {
    time.duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}
use super::conversation::at;
use super::conversation::{context_limit, context_parts, measured_parts, merge_cards};

/// How long the background path waits before asking the SDK again for a transcript it could
/// not find (RO4): each ask starts the Node sidecar.
const LOOKUP_RETRY: Duration = Duration::from_secs(30);
/// Bytes at the start of a transcript that tell a replaced file from a grown one.
const HEAD: usize = 64;

#[derive(Default, Serialize, Deserialize)]
struct Fold {
    name: Option<String>,
    /// The first non-empty `ai-title`; later ones never replace it.
    first_title: Option<String>,
    custom_name: Option<String>,
    used: Option<u64>,
    limit: Option<u64>,
    measured: Option<Vec<ContextPart>>,
    card: ConversationCard,
}

impl Fold {
    fn push(&mut self, record: &Value) -> Result<(), regex::Error> {
        if *at(record, "type") == "assistant" {
            let message = at(record, "message");
            let content = at(message, "content");
            let text = if let Some(text) = content.as_str() {
                text.to_owned()
            } else {
                content
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|block| *at(block, "type") == "text")
                    .filter_map(|block| at(block, "text").as_str())
                    .collect::<Vec<_>>()
                    .join("\n")
            };
            merge_cards(&mut self.card, &text)?;
            self.limit = at(message, "model").as_str().and_then(context_limit);
            let usage = at(message, "usage");
            self.used = at(usage, "input_tokens").as_u64().and_then(|input| {
                input
                    .checked_add(at(usage, "cache_read_input_tokens").as_u64().unwrap_or(0))?
                    .checked_add(
                        at(usage, "cache_creation_input_tokens")
                            .as_u64()
                            .unwrap_or(0),
                    )
            });
        }
        let categories = at(at(record, "contextUsage"), "categories");
        if *at(record, "type") == "system"
            && *at(record, "subtype") == "local_command"
            && (*at(at(record, "commandRun"), "command") == "context" || categories.is_array())
        {
            self.measured = Some(measured_parts(categories));
        }
        if *at(record, "type") == "custom-title"
            && let Some(title) = at(record, "customTitle")
                .as_str()
                .filter(|s| !s.trim().is_empty())
        {
            self.custom_name = Some(title.to_owned());
        }
        if *at(record, "type") == "ai-title"
            && let Some(title) = at(record, "aiTitle")
                .as_str()
                .filter(|s| !s.trim().is_empty())
        {
            self.name = Some(title.to_owned());
            self.first_title.get_or_insert_with(|| title.to_owned());
        }
        Ok(())
    }

    fn overview(&self, id: &str) -> ConversationOverview {
        let mut card = self.card.clone();
        if card.facts.as_ref().is_some_and(Vec::is_empty) {
            card.facts = None;
        }
        ConversationOverview {
            program: "Claude Code".into(),
            id: id.into(),
            name: self.custom_name.clone().or_else(|| self.name.clone()),
            used: self.used,
            limit: self.limit,
            context_parts: self
                .used
                .zip(self.measured.clone())
                .and_then(|(used, parts)| context_parts(used, parts)),
            card: (card != ConversationCard::default()).then_some(card),
            read_at: None,
        }
    }
}

/// TR8929c: what a read leaves with the Agent, so a restarted Daemon reads only the bytes after
/// `offset`.
#[derive(Serialize, Deserialize)]
struct Stored {
    head: Vec<u8>,
    offset: u64,
    read_at: Option<SystemTime>,
    fold: Fold,
}

impl Stored {
    fn path(dir: &Path, id: &str) -> Option<PathBuf> {
        id.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
            .then(|| dir.join("agents").join(format!("{id}.read.json")))
    }

    fn load(dir: &Path, id: &str) -> Option<Self> {
        serde_json::from_slice(&std::fs::read(Self::path(dir, id)?).ok()?).ok()
    }

    fn save(dir: &Path, id: &str, entry: &Entry) {
        let Some(path) = Self::path(dir, id) else {
            return;
        };
        let Ok(value) = serde_json::to_value(StoredRef {
            head: &entry.head,
            offset: entry.offset,
            read_at: entry.read_at,
            fold: &entry.fold,
        }) else {
            return;
        };
        // A snapshot that cannot be written only costs the next restart a whole read.
        let _ = crate::launch_files::replace_file(&path, &value);
    }
}

#[derive(Serialize)]
struct StoredRef<'a> {
    head: &'a [u8],
    offset: u64,
    read_at: Option<SystemTime>,
    fold: &'a Fold,
}

/// One transcript as last read: where, at what size and time, and what its complete lines say.
struct Entry {
    path: Option<PathBuf>,
    /// When the SDK last failed to find the transcript, while `path` is unknown.
    missing_since: Option<Instant>,
    len: u64,
    modified: Option<SystemTime>,
    head: Vec<u8>,
    /// Bytes up to the end of the last complete line read.
    offset: u64,
    fold: Fold,
    overview: Option<ConversationOverview>,
    /// When the last read that parsed bytes happened.
    read_at: Option<SystemTime>,
}

impl Entry {
    fn new() -> Self {
        Self {
            path: None,
            missing_since: None,
            len: 0,
            modified: None,
            head: Vec::new(),
            offset: 0,
            fold: Fold::default(),
            overview: None,
            read_at: None,
        }
    }

    /// Forget what was read; keep where the transcript is or when it was last not found.
    fn reset(&mut self) {
        *self = Self {
            path: self.path.take(),
            missing_since: self.missing_since.take(),
            ..Self::new()
        };
    }
}

#[derive(Default)]
pub(super) struct OverviewCache {
    entries: Mutex<HashMap<String, Arc<Mutex<Entry>>>>,
    /// The transcripts a `rail.tree` asked to keep current: id to its watch on the stream, none
    /// while the first read runs.
    watches: Mutex<HashMap<String, Option<crate::file_stream::Handle>>>,
    parsed: AtomicU64,
    /// SDK lookups of a transcript's path, each one Node sidecar start.
    lookups: AtomicU64,
    /// An isolated observer's hold, run before each background read (RO3).
    hold: OnceLock<Box<dyn Fn() + Send + Sync>>,
}

impl OverviewCache {
    fn entry(&self, id: &str) -> Arc<Mutex<Entry>> {
        Arc::clone(
            self.entries
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .entry(id.to_owned())
                .or_insert_with(|| Arc::new(Mutex::new(Entry::new()))),
        )
    }
}

fn read_new(path: &Path, entry: &mut Entry) -> std::io::Result<u64> {
    let meta = std::fs::metadata(path)?;
    let (len, modified) = (meta.len(), meta.modified().ok());
    if len == entry.len && modified == entry.modified {
        return Ok(0);
    }
    let mut file = std::fs::File::open(path)?;
    let mut head = vec![0; HEAD.min(entry.offset as usize)];
    let replaced = len < entry.offset
        || modified < entry.modified
        || file.read_exact(&mut head).is_err()
        || entry.head.get(..head.len()) != Some(head.as_slice());
    if replaced {
        entry.reset();
    }
    file.seek(SeekFrom::Start(entry.offset))?;
    let mut bytes = Vec::new();
    file.take(len.saturating_sub(entry.offset))
        .read_to_end(&mut bytes)?;
    let complete = bytes
        .iter()
        .rposition(|b| *b == b'\n')
        .map_or(0, |end| end + 1);
    let Some(done) = bytes.get(..complete) else {
        return Err(std::io::Error::other(
            "transcript read shorter than its last line",
        ));
    };
    for line in done.split(|b| *b == b'\n') {
        if let Ok(record) = serde_json::from_slice::<Value>(line) {
            entry.fold.push(&record).map_err(std::io::Error::other)?;
        }
    }
    if entry.head.len() < HEAD {
        let room = HEAD.saturating_sub(entry.head.len());
        entry.head.extend(done.iter().take(room));
    }
    entry.offset += complete as u64;
    entry.len = len;
    entry.modified = modified;
    if complete > 0 {
        entry.read_at = Some(SystemTime::now());
    }
    Ok(complete as u64)
}

impl Launcher {
    /// RO2: the overview as last read, with no file read and no parse.
    pub fn cached_overview(&self, id: &str) -> Option<ConversationOverview> {
        let entry = self
            .overviews
            .entries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(id)
            .cloned()?;
        let entry = entry.lock().unwrap_or_else(|e| e.into_inner());
        entry.overview.clone()
    }

    /// RO1: bring `id`'s overview up to its transcript, parsing only what was appended. Holds
    /// no lock another call waits on. Whether the overview changed.
    pub fn refresh_overview(&self, cwd: &Path, id: &str) -> bool {
        self.refresh_after(cwd, id, Duration::ZERO)
    }

    /// RO1 and RO4: as `refresh_overview`, but a transcript the SDK did not find is looked up
    /// again only once `retry` has passed since that lookup.
    fn refresh_after(&self, cwd: &Path, id: &str, retry: Duration) -> bool {
        if let Some(hold) = self.overviews.hold.get() {
            hold();
        }
        let entry = self.overviews.entry(id);
        let mut entry = entry.lock().unwrap_or_else(|e| e.into_inner());
        let before = entry.overview.clone();
        let dir = self.rup_dir();
        if entry.offset == 0
            && let Some(stored) = dir.as_deref().and_then(|dir| Stored::load(dir, id))
        {
            entry.head = stored.head;
            entry.offset = stored.offset;
            entry.read_at = stored.read_at;
            entry.fold = stored.fold;
        }
        if entry.path.is_none() && entry.missing_since.is_none_or(|at| at.elapsed() >= retry) {
            self.overviews.lookups.fetch_add(1, Ordering::Relaxed);
            entry.path = self.conversation_path(cwd, id).ok();
            entry.missing_since = entry.path.is_none().then(Instant::now);
        }
        match entry.path.clone().map(|path| read_new(&path, &mut entry)) {
            Some(Ok(parsed)) => {
                self.overviews.parsed.fetch_add(parsed, Ordering::Relaxed);
                if let (true, Some(dir)) = (parsed > 0, dir.as_deref()) {
                    Stored::save(dir, id, &entry);
                }
                entry.overview = Some(ConversationOverview {
                    read_at: entry.read_at.map(epoch_secs),
                    ..entry.fold.overview(id)
                });
            }
            _ => {
                entry.reset();
            }
        }
        entry.overview != before
    }

    /// A9: the first `ai-title` Claude Code wrote to `id`'s transcript, read through the
    /// incremental reader.
    pub fn first_title(&self, cwd: &Path, id: &str) -> Option<String> {
        self.refresh_overview(cwd, id);
        let entry = self.overviews.entry(id);
        let entry = entry.lock().unwrap_or_else(|e| e.into_inner());
        entry.fold.first_title.clone()
    }

    /// RO2: keep `id`'s overview current from a task of its own, calling `changed` whenever it
    /// moves. A caller only asks; it never waits on a read. TR8929a: the first ask reads the
    /// transcript and watches its file on the Daemon's stream; each change then reads only the
    /// bytes after the stored offset, and no timer runs between changes.
    pub fn keep_overview(&self, cwd: &Path, id: &str, changed: impl Fn() + Send + Sync + 'static) {
        {
            let mut watches = self
                .overviews
                .watches
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            if watches.contains_key(id) {
                return;
            }
            watches.insert(id.to_owned(), None);
        }
        let Ok(runtime) = tokio::runtime::Handle::try_current() else {
            self.overviews
                .watches
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .remove(id);
            return;
        };
        let (launcher, cwd, id) = (self.clone(), cwd.to_path_buf(), id.to_owned());
        let changed = Arc::new(changed);
        runtime.spawn_blocking(move || {
            let moved = launcher.refresh_after(&cwd, &id, LOOKUP_RETRY);
            let path = launcher.overviews.entry(&id);
            let path = path.lock().unwrap_or_else(|e| e.into_inner()).path.clone();
            let handle = path.and_then(|path| {
                let file = path.canonicalize().ok()?;
                let (reader, announce, cwd, id) = (
                    launcher.clone(),
                    Arc::clone(&changed),
                    cwd.clone(),
                    id.clone(),
                );
                Some(crate::file_stream::shared().register(
                    &file,
                    crate::file_stream::Scope::File,
                    move |_| {
                        if reader.refresh_after(&cwd, &id, LOOKUP_RETRY) {
                            announce();
                        }
                    },
                ))
            });
            let mut watches = launcher
                .overviews
                .watches
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            match handle {
                Some(handle) => {
                    watches.insert(id.clone(), Some(handle));
                }
                // RO4: no transcript yet; the next ask looks again once `LOOKUP_RETRY` passed.
                None => {
                    watches.remove(&id);
                }
            }
            drop(watches);
            // An append between the first read and the watch has no event to wake a read.
            let moved = launcher.refresh_after(&cwd, &id, LOOKUP_RETRY) | moved;
            if moved {
                changed();
            }
        });
    }

    /// TR8929e: when the read behind `id`'s cached overview happened.
    pub fn overview_read_at(&self, id: &str) -> Option<SystemTime> {
        let entry = self
            .overviews
            .entries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(id)
            .cloned()?;
        let entry = entry.lock().unwrap_or_else(|e| e.into_inner());
        entry.read_at
    }

    /// RO3: run `hold` before each read, for an isolated observer that keeps the reader pending.
    #[must_use]
    pub fn with_overview_hold(self, hold: impl Fn() + Send + Sync + 'static) -> Self {
        let _ = self.overviews.hold.set(Box::new(hold));
        self
    }

    /// RO1's call count: transcript bytes parsed so far, by every read of this Launcher.
    #[cfg(any(test, feature = "test-support"))]
    pub fn overview_bytes_parsed(&self) -> u64 {
        self.overviews.parsed.load(Ordering::Relaxed)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    const ID: &str = "11111111-1111-1111-1111-111111111111";

    #[tokio::test]
    async fn ro4_a_missing_transcript_is_looked_up_once_per_retry() {
        let dir = tempfile::tempdir().unwrap();
        let mut launcher = Launcher::new(
            "unused",
            dir.path().join("claude.json"),
            dir.path().join("rup"),
            None,
        );
        // No sidecar: every lookup fails at once, as for a stopped Agent with no transcript.
        launcher.sidecar = None;
        for _ in 0..3 {
            launcher.keep_overview(dir.path(), ID, || {});
            while launcher.overviews.watches.lock().unwrap().contains_key(ID) {
                tokio::task::yield_now().await;
            }
        }
        assert_eq!(launcher.overviews.lookups.load(Ordering::Relaxed), 1);
    }
}
