//! Optional Project-owned worktrunk enrichment; never a source of Base-relative git state.
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Deserialize;
use wait_timeout::ChildExt;

use crate::pr_checks::{self, Evidence, Gap};

const LIMIT: u64 = 8 * 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(10);
const LOCAL_INTERVAL: Duration = Duration::from_secs(5);
const FULL_INTERVAL: Duration = Duration::from_secs(60);
const ARGV: &[&str] = &[
    "list",
    "--format=json",
    "--config",
    "/dev/null",
    "--config-set",
    "list.summary=false",
    "--config-set",
    "list.json-schema=2",
];

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Identity {
    pub agent: String,
    pub path: PathBuf,
    pub branch: String,
    pub base: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Facts {
    pub ci: Option<(String, bool)>,
    pub pr: Option<(u64, bool)>,
    /// U7371b: worktrunk's `display.state` is `integrated`.
    pub integrated: bool,
    /// NR10: the PR's required checks and whether the read has gone stale.
    pub evidence: Option<(Evidence, bool)>,
}

#[derive(Deserialize)]
struct Envelope {
    schema: u32,
    #[serde(rename = "repo")]
    _repo: BTreeMap<String, serde_json::Value>,
    collected: Collected,
    items: Vec<Row>,
}
#[derive(Deserialize)]
struct Collected {
    ci: bool,
    summary: bool,
}
#[derive(Deserialize)]
struct Row {
    branch: Option<String>,
    worktree: Option<Location>,
    checks: Option<Checks>,
    pr: Option<Pr>,
    display: Option<Display>,
}
#[derive(Deserialize)]
struct Display {
    state: Option<String>,
}
#[derive(Deserialize)]
struct Location {
    path: PathBuf,
    #[serde(default)]
    duplicate_branch: bool,
    #[serde(default)]
    detached: bool,
}
#[derive(Deserialize)]
struct Checks {
    status: Option<String>,
    stale: bool,
    source: String,
}
#[derive(Deserialize)]
struct Pr {
    number: Option<std::num::NonZeroU64>,
    mergeable: Option<bool>,
}

fn parse(bytes: &[u8]) -> Result<Envelope, String> {
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > LIMIT {
        return Err("worktrunk stdout exceeded 8 MiB".into());
    }
    let envelope: Envelope = serde_json::from_slice(bytes).map_err(|err| err.to_string())?;
    if envelope.schema != 2 || envelope.collected.summary {
        return Err("unsupported worktrunk schema/configuration".into());
    }
    // Deserializing the envelope rejects scalar/array repository shapes without binding
    // local ownership to a forge URL (fork PRs can target a different repository).
    if envelope.items.iter().any(|row| {
        row.checks
            .as_ref()
            .is_some_and(|checks| !matches!(checks.source.as_str(), "pr" | "branch"))
    }) {
        return Err("unsupported check source".into());
    }
    // JSON numbers cross into the TypeScript client; refuse rounding a PR identity.
    if envelope.items.iter().any(|row| {
        row.pr
            .as_ref()
            .and_then(|pr| pr.number)
            .is_some_and(|number| number.get() > 9_007_199_254_740_991)
    }) {
        return Err("PR number exceeds exact client integer range".into());
    }
    Ok(envelope)
}

impl Row {
    fn facts(&self) -> Facts {
        let ci = self.checks.as_ref().and_then(|checks| {
            let status = if self
                .pr
                .as_ref()
                .is_some_and(|pr| pr.mergeable == Some(false))
            {
                Some("conflicts")
            } else {
                checks.status.as_deref().map(|status| match status {
                    "passed" | "failed" | "running" => status,
                    _ => "unknown",
                })
            };
            status.map(|state| (state.to_owned(), checks.stale))
        });
        Facts {
            ci,
            pr: self
                .pr
                .as_ref()
                .and_then(|pr| pr.number)
                .map(|number| (number.get(), false)),
            integrated: self
                .display
                .as_ref()
                .is_some_and(|display| display.state.as_deref() == Some("integrated")),
            evidence: None,
        }
    }
}

struct Cached {
    facts: Facts,
    success: Instant,
}
#[derive(Default)]
struct Lane {
    since: Option<Instant>,
    running: bool,
}
#[derive(Default)]
struct State {
    lanes: [Lane; 2],
    facts: BTreeMap<Identity, Cached>,
}
impl State {
    fn lane(&mut self, full: bool) -> &mut Lane {
        let [local, forge] = &mut self.lanes;
        if full { forge } else { local }
    }
}

/// The cache, or `None` once a panicking holder poisoned it: this enrichment is optional, so a
/// poisoned cache admits no collection and serves no facts rather than serving state a panic cut
/// short.
fn lock(state: &Mutex<State>) -> Option<std::sync::MutexGuard<'_, State>> {
    state.lock().ok()
}

/// A single holder lives in `Shared`. Workers own no Agents/Project reference;
/// dropping the holder cancels both groups, even while a forge CLI is stalled.
pub(super) struct Collector {
    state: Arc<Mutex<State>>,
    cancelled: Arc<AtomicBool>,
    /// A collection finished and its facts are kept.
    published: Arc<tokio::sync::Notify>,
    executable: PathBuf,
    gh: PathBuf,
}
impl Default for Collector {
    fn default() -> Self {
        Self {
            state: Arc::new(Mutex::new(State::default())),
            cancelled: Arc::new(AtomicBool::new(false)),
            published: Arc::default(),
            executable: PathBuf::from("wt"),
            gh: PathBuf::from("gh"),
        }
    }
}
impl Drop for Collector {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Release);
    }
}

impl Collector {
    pub(super) fn published(&self) -> Arc<tokio::sync::Notify> {
        Arc::clone(&self.published)
    }

    /// OC8788c: collection starts on a signal (a Worktree kept, its refs moved), never from a read.
    /// A signal clears the cooldown, which only spaces process starts against a stalled tool.
    pub(super) fn signal(&self, shared: &Arc<super::Shared>) {
        if let Some(mut state) = lock(&self.state) {
            for lane in &mut state.lanes {
                if !lane.running {
                    lane.since = None;
                }
            }
        }
        self.refresh(shared);
    }

    pub(super) fn facts_of(
        &self,
        id: &str,
        record: &contracts::agent::Worktree,
        head: Option<&str>,
    ) -> Option<Facts> {
        let identity = Identity {
            agent: id.to_owned(),
            path: PathBuf::from(&record.path),
            branch: record.branch.clone(),
            base: record.base.clone(),
        };
        self.read(&identity, Instant::now(), head)
    }

    /// Admission is memory-only. Neither git ownership reads nor wt execution can
    /// hold this lock or the git execution lock across collection.
    pub(super) fn refresh(&self, shared: &Arc<super::Shared>) {
        for full in [false, true] {
            let now = Instant::now();
            if !self.admit(full, now) {
                continue;
            }
            let weak = Arc::downgrade(shared);
            let state = Arc::clone(&self.state);
            let cancelled = Arc::clone(&self.cancelled);
            let published = Arc::clone(&self.published);
            let executable = self.executable.clone();
            let gh = self.gh.clone();
            let project = shared.project_dir.clone();
            let git = shared.git.reader();
            // The Rail snapshot is taken on the worker; no filesystem read is added
            // to worktree_state's interaction path.
            tokio::task::spawn_blocking(move || {
                let snapshot = weak.upgrade().and_then(|shared| identities(&shared));
                let mut result = snapshot
                    .as_ref()
                    .ok_or_else(|| "Project unavailable".into())
                    .and_then(|ids| collect(&executable, &project, &git, ids, full, &cancelled));
                if full && let Ok(results) = &mut result {
                    attach_evidence(&gh, results, &cancelled);
                }
                let current = weak.upgrade().and_then(|shared| identities(&shared));
                publish(
                    &state,
                    full,
                    result,
                    current.unwrap_or_default(),
                    &cancelled,
                    Instant::now(),
                );
                published.notify_one();
            });
        }
    }

    fn admit(&self, full: bool, now: Instant) -> bool {
        let Some(mut state) = lock(&self.state) else {
            return false;
        };
        let lane = state.lane(full);
        let interval = if full { FULL_INTERVAL } else { LOCAL_INTERVAL };
        if lane.running
            || lane
                .since
                .is_some_and(|start| now.duration_since(start) < interval)
        {
            return false;
        }
        lane.since = Some(now);
        lane.running = true;
        true
    }

    /// Reads the registered identity's facts, invalidating a changed or unreadable head.
    pub(super) fn read(
        &self,
        identity: &Identity,
        now: Instant,
        head: Option<&str>,
    ) -> Option<Facts> {
        let mut state = lock(&self.state)?;
        let cached = state.facts.get_mut(identity)?;
        let moved = cached
            .facts
            .evidence
            .as_ref()
            .is_some_and(|(evidence, stale)| {
                !stale
                    && match evidence {
                        Evidence::Complete(read) | Evidence::Pending(read) => {
                            head != Some(&read.head)
                        }
                        Evidence::Incomplete(_) => false,
                    }
            });
        if moved {
            stale(&mut cached.facts);
        }
        let mut facts = cached.facts.clone();
        if now.duration_since(cached.success) >= FULL_INTERVAL {
            stale(&mut facts);
        }
        if moved {
            // Bypass the minute-long cooldown after a local commit/push; collection
            // remains in the background, so no forge read blocks local state.
            state.lane(true).since = None;
        }
        Some(facts)
    }
}

fn identities(shared: &super::Shared) -> Option<Vec<Identity>> {
    Some(
        shared
            .rail()
            .tree()
            .ok()?
            .into_iter()
            .filter_map(|node| {
                let record = node.worktree()?;
                Some(Identity {
                    agent: node.base.id,
                    path: PathBuf::from(record.path),
                    branch: record.branch,
                    base: record.base,
                })
            })
            .collect(),
    )
}

fn stale(facts: &mut Facts) {
    if let Some((_, stale)) = &mut facts.ci {
        *stale = true;
    }
    if let Some((_, stale)) = &mut facts.pr {
        *stale = true;
    }
    if let Some((_, stale)) = &mut facts.evidence {
        *stale = true;
    }
}

/// NR10: reads each matched PR's required checks with `gh` in its Worktree, within one shared
/// deadline; a row the deadline or a cancel reaches keeps an unavailable read, never a pass.
fn attach_evidence(gh: &Path, results: &mut Results, cancelled: &AtomicBool) {
    let deadline = Instant::now() + TIMEOUT;
    for (id, facts) in results.iter_mut() {
        if facts.pr.is_none() {
            continue;
        }
        let left = deadline.saturating_duration_since(Instant::now());
        let evidence = if cancelled.load(Ordering::Acquire) || left.is_zero() {
            Evidence::Incomplete(Gap::TimedOut)
        } else {
            pr_checks::read(gh, &id.path, left)
        };
        let evidence = match evidence {
            Evidence::Complete(ref read) | Evidence::Pending(ref read)
                if facts.pr.is_none_or(|(number, _)| number != read.number) =>
            {
                Evidence::Incomplete(Gap::ReadFailed)
            }
            evidence => evidence,
        };
        facts.evidence = Some((evidence, false));
    }
}

type Results = BTreeMap<Identity, Facts>;
fn publish(
    state: &Mutex<State>,
    full: bool,
    result: Result<Results, String>,
    current: Vec<Identity>,
    cancelled: &AtomicBool,
    now: Instant,
) {
    let Some(mut state) = lock(state) else {
        return;
    };
    let lane = state.lane(full);
    lane.running = false;
    // Git preflight can delay the actual spawn. Cooling down from completion
    // also bounds process start spacing, rather than only request admission.
    lane.since = Some(now);
    if cancelled.load(Ordering::Acquire) {
        state.facts.clear();
        return;
    }
    let current: BTreeSet<_> = current.into_iter().collect();
    state.facts.retain(|id, _| current.contains(id));
    if !full {
        if result.is_err() {
            for cached in state.facts.values_mut() {
                stale(&mut cached.facts);
            }
        }
        return;
    }
    match result {
        Ok(results) => {
            for id in current {
                match results.get(&id) {
                    Some(facts) if facts.ci.is_some() || facts.pr.is_some() || facts.integrated => {
                        state.facts.insert(
                            id,
                            Cached {
                                facts: facts.clone(),
                                success: now,
                            },
                        );
                    }
                    Some(_) => {
                        // Null/missing forge facts cannot turn a previous result fresh.
                        if let Some(cached) = state.facts.get_mut(&id) {
                            stale(&mut cached.facts);
                        }
                    }
                    None => {
                        state.facts.remove(&id);
                    }
                }
            }
        }
        Err(_) => {
            for cached in state.facts.values_mut() {
                stale(&mut cached.facts);
            }
        }
    }
}

fn collect(
    executable: &Path,
    project: &Path,
    git: &super::worktree::Git,
    identities: &[Identity],
    full: bool,
    cancelled: &AtomicBool,
) -> Result<Results, String> {
    let deadline = Instant::now() + TIMEOUT;
    let git = git.read_until(deadline);
    if !git
        .collection_permitted(project)
        .map_err(|err| err.message)?
    {
        return Err("configured merge driver prevents read-only collection".into());
    }
    let registered = git
        .registered_worktrees(project)
        .map_err(|err| err.message)?;
    let envelope = parse(&execute_until(
        executable, project, full, cancelled, deadline,
    )?)?;
    if envelope.collected.ci != full {
        return Err("unexpected collection mode".into());
    }
    // Re-read registration after wt: an external checkout must not relabel an old reply.
    let current = git
        .registered_worktrees(project)
        .map_err(|err| err.message)?;
    Ok(match_rows(&envelope, identities, &registered, &current))
}

fn match_rows(
    envelope: &Envelope,
    identities: &[Identity],
    registered: &[(PathBuf, Option<String>)],
    current: &[(PathBuf, Option<String>)],
) -> Results {
    let mut rows: BTreeMap<PathBuf, Vec<&Row>> = BTreeMap::new();
    for row in &envelope.items {
        if let Some(location) = &row.worktree
            && let Ok(path) = location.path.canonicalize()
        {
            rows.entry(path).or_default().push(row);
        }
    }
    let mut owners: BTreeMap<PathBuf, Vec<&Identity>> = BTreeMap::new();
    for id in identities {
        if let Ok(path) = id.path.canonicalize() {
            owners.entry(path).or_default().push(id);
        }
    }
    let mut results = Results::new();
    for (path, ids) in owners {
        let [id] = ids.as_slice() else {
            continue;
        };
        let Some(entries) = rows.get(&path) else {
            continue;
        };
        let [row] = entries.as_slice() else {
            continue;
        };
        let reference = Some(format!("refs/heads/{}", id.branch));
        let owns = |entries: &[(PathBuf, Option<String>)]| {
            entries
                .iter()
                .filter(|(p, b)| p == &path && b == &reference)
                .count()
                == 1
                && entries.iter().filter(|(_, b)| b == &reference).count() == 1
        };
        if row.branch.as_deref() != Some(&id.branch)
            || !owns(registered)
            || !owns(current)
            || row
                .worktree
                .as_ref()
                .is_some_and(|w| w.duplicate_branch || w.detached)
        {
            continue;
        }
        results.insert((*id).clone(), row.facts());
    }
    results
}

#[cfg(test)]
fn execute(
    executable: &Path,
    project: &Path,
    full: bool,
    cancelled: &AtomicBool,
) -> Result<Vec<u8>, String> {
    execute_until(
        executable,
        project,
        full,
        cancelled,
        Instant::now() + TIMEOUT,
    )
}

fn execute_until(
    executable: &Path,
    project: &Path,
    full: bool,
    cancelled: &AtomicBool,
    deadline: Instant,
) -> Result<Vec<u8>, String> {
    let mut command = rpc::busy::command(executable);
    // The release also supports WORKTRUNK__* scalar overrides. Remove them so
    // neither file config nor ambient environment can add executable columns.
    for (key, _) in std::env::vars_os() {
        if key.to_string_lossy().starts_with("WORKTRUNK_") {
            command.env_remove(key);
        }
    }
    command
        .current_dir(project)
        .args(ARGV)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .env("WORKTRUNK_CONFIG_PATH", "/dev/null")
        .env("WORKTRUNK_SYSTEM_CONFIG_PATH", "/dev/null")
        .env("WORKTRUNK_PROJECT_CONFIG_PATH", "/dev/null")
        .env("WORKTRUNK_VERBOSE", "0")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GH_PROMPT_DISABLED", "1")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GCM_INTERACTIVE", "Never")
        .env("GIT_CONFIG_COUNT", "2")
        .env("GIT_CONFIG_KEY_0", "core.fsmonitor")
        .env("GIT_CONFIG_VALUE_0", "false")
        .env("GIT_CONFIG_KEY_1", "core.hooksPath")
        .env("GIT_CONFIG_VALUE_1", "/dev/null");
    if full {
        command.arg("--full");
    }
    command.stdout(Stdio::piped()).process_group(0);
    rpc::busy::counted(&mut command, |command| {
        wait_for(command, cancelled, deadline)
    })
}

fn wait_for(
    command: &mut Command,
    cancelled: &AtomicBool,
    deadline: Instant,
) -> Result<Vec<u8>, String> {
    // Reuse Git::output's owned process group. A nonblocking pipe caps memory
    // without an unbounded temporary file or a descendant holding EOF hostage.
    let mut child = command.spawn().map_err(|err| err.to_string())?;
    let Some(mut stdout) = child.stdout.take() else {
        let _ = child.kill();
        let _ = child.wait();
        return Err("worktrunk stdout was not piped".into());
    };
    let mut bytes = Vec::new();
    let configured = rustix::fs::fcntl_setfl(&stdout, rustix::fs::OFlags::NONBLOCK)
        .map_err(|err| err.to_string());
    let result = configured.and_then(|()| {
        loop {
            if let Err(err) = drain(&mut stdout, &mut bytes, cancelled, deadline) {
                break Err(err);
            }
            // Keep servicing the bounded pipe and Project cancellation between waits.
            let pause =
                Duration::from_millis(5).min(deadline.saturating_duration_since(Instant::now()));
            match child.wait_timeout(pause) {
                Ok(Some(status)) if status.success() => break Ok(()),
                Ok(Some(status)) => break Err(format!("worktrunk exited {status}")),
                Err(err) => break Err(err.to_string()),
                Ok(None) => {}
            }
        }
    });
    if let Some(pid) = i32::try_from(child.id())
        .ok()
        .and_then(rustix::process::Pid::from_raw)
    {
        // The child may already be reaped; ESRCH is harmless. Descendants must die too.
        let _ = rustix::process::kill_process_group(pid, rustix::process::Signal::KILL);
    }
    // Always reap on timeout/cancellation, including when a descendant retains stdout.
    let reaped = child.wait().map_err(|err| err.to_string());
    result?;
    reaped?;
    drain(&mut stdout, &mut bytes, cancelled, deadline)?;
    Ok(bytes)
}

fn drain(
    stdout: &mut std::process::ChildStdout,
    bytes: &mut Vec<u8>,
    cancelled: &AtomicBool,
    deadline: Instant,
) -> Result<(), String> {
    let mut buffer = [0; 8192];
    loop {
        if cancelled.load(Ordering::Acquire) {
            return Err("Project closed".into());
        }
        if Instant::now() >= deadline {
            return Err("worktrunk timed out".into());
        }
        match stdout.read(&mut buffer) {
            Ok(0) => return Ok(()),
            Ok(count) => {
                if u64::try_from(bytes.len() + count).unwrap_or(u64::MAX) > LIMIT {
                    return Err("worktrunk stdout exceeded 8 MiB".into());
                }
                let Some(read) = buffer.get(..count) else {
                    return Err("worktrunk read overran its buffer".into());
                };
                bytes.extend_from_slice(read);
            }
            Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => return Ok(()),
            Err(err) if err.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(err) => return Err(err.to_string()),
        }
    }
}

/// NR7 fixture seam for a Daemon test: gives the Agent a Worktree at `path` (a git repository on
/// `main` with a `base` branch) and publishes one passing full read for it, reading its PR's
/// required checks with `gh`, so `agent.worktreeState` serves that evidence.
#[cfg(feature = "test-support")]
impl super::Agents {
    pub async fn set_evidence_from_gh(
        &self,
        id: &str,
        path: &Path,
        gh: &Path,
    ) -> Result<(), String> {
        let shared = &self.shared;
        let agent = crate::rail::agent_id(id).map_err(|err| format!("bad Agent id: {err:?}"))?;
        shared
            .rail()
            .set_worktree(
                agent,
                &contracts::agent::Worktree {
                    path: path.to_string_lossy().into_owned(),
                    branch: "main".into(),
                    base: "base".into(),
                    adopted: false,
                },
            )
            .map_err(|err| format!("cannot set Worktree: {err:?}"))?;
        for lane in &mut lock(&shared.worktrunk.state)
            .ok_or("Worktrunk state poisoned")?
            .lanes
        {
            lane.since = Some(Instant::now());
        }
        // `publish` ends each in-flight collection. Let it finish before installing
        // fixture evidence, so its late result cannot overwrite this observation.
        let deadline = Instant::now() + TIMEOUT;
        while lock(&shared.worktrunk.state)
            .ok_or("Worktrunk state poisoned")?
            .lanes
            .iter()
            .any(|lane| lane.running)
        {
            if Instant::now() >= deadline {
                return Err("fixture collector did not finish".into());
            }
            tokio::task::yield_now().await;
        }
        let ids = identities(shared).ok_or("no Worktree identities")?;
        let identity = ids
            .iter()
            .find(|i| i.agent == id)
            .ok_or("Agent has no Worktree identity")?
            .clone();
        let row = serde_json::json!({"branch":"main","worktree":{"path":identity.path},"checks":{"status":"passed","source":"pr","stale":false},"pr":{"number":23}});
        let bytes = serde_json::to_vec(&serde_json::json!({"schema":2,"repo":{},"collected":{"ci":true,"summary":false},"items":[row]}))
            .map_err(|err| err.to_string())?;
        let recorded = parse(&bytes).map_err(|err| format!("{err:?}"))?;
        let facts = recorded.items.first().ok_or("no recorded item")?.facts();
        let mut results = BTreeMap::from([(identity, facts)]);
        attach_evidence(gh, &mut results, &shared.worktrunk.cancelled);
        publish(
            &shared.worktrunk.state,
            true,
            Ok(results),
            ids,
            &shared.worktrunk.cancelled,
            Instant::now(),
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests;

impl super::Agents {
    #[cfg(test)]
    pub(crate) fn worktree_facts(
        &self,
        id: &str,
        expected: &contracts::agent::Worktree,
        head: Option<&str>,
    ) -> Option<Facts> {
        self.shared.worktree_facts(id, expected, head)
    }
}
