//! OC8788a: the Daemon holds each Agent's Worktree state and recomputes it only when that
//! Worktree's files, index or refs change, then sends it as an Event.
use super::*;
use crate::pr_checks::Evidence;
use crate::worktree::WorktreeError;
use contracts::agent::{WorktreeCi, WorktreeCiState, WorktreePr, WorktreeStateEvent};
use notify::Watcher;
use std::collections::HashSet;
use tokio::sync::Notify;

/// Changes arriving within this window recompute once.
const QUIET: Duration = Duration::from_millis(250);
/// While a forge fact is still pending, Worktrunk is asked again this often.
const PENDING: Duration = Duration::from_secs(60);

struct Kept {
    record: contracts::agent::Worktree,
    state: WorktreeState,
    _watches: Vec<notify::RecommendedWatcher>,
}

#[derive(Default)]
pub(super) struct Holds {
    kept: Mutex<HashMap<String, Kept>>,
    dirty: Mutex<HashSet<String>>,
    /// The worker's wake, kept once it runs.
    wake: Arc<Notify>,
    started: std::sync::OnceLock<()>,
}

impl Holds {
    pub(super) fn kept(
        &self,
        id: &str,
        record: &contracts::agent::Worktree,
    ) -> Option<WorktreeState> {
        let kept = self.kept.lock().unwrap_or_else(|e| e.into_inner());
        kept.get(id)
            .filter(|kept| &kept.record == record)
            .map(|kept| kept.state.clone())
    }

    pub(super) fn mark(&self, id: &str) {
        self.dirty
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(id.to_owned());
        self.wake.notify_one();
    }

    /// A change the worker has not recomputed yet: a read settles it first, so it never answers
    /// from before a change the Daemon already saw.
    pub(super) fn take_dirty(&self, id: &str) -> bool {
        self.dirty
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(id)
    }

    fn mark_all(&self) {
        let ids: Vec<String> = self
            .kept
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .keys()
            .cloned()
            .collect();
        for id in ids {
            self.mark(&id);
        }
    }
}

fn pending(state: &WorktreeState) -> bool {
    state
        .ci
        .as_ref()
        .is_some_and(|ci| ci.state == WorktreeCiState::Running)
}

/// Which changes of the Worktree's own files matter: build output and the Daemon's own folder do not.
fn counts(root: &Path, path: &Path) -> bool {
    let Ok(rest) = path.strip_prefix(root) else {
        return true;
    };
    !matches!(
        rest.components()
            .next()
            .and_then(|c| c.as_os_str().to_str()),
        Some("target" | "node_modules" | ".roundup")
    )
}

impl Shared {
    /// G3: the Worktree's state from git and Worktrunk's kept facts. Reads only; starts no `wt`.
    pub(super) async fn compute_worktree_state(
        &self,
        id: &str,
        fresh: bool,
    ) -> Result<WorktreeState, RpcError> {
        let record = self.node(id)?.worktree();
        let Some(record) = record else {
            return Err(RpcError::new(code::NOT_FOUND, format!("no_worktree: {id}")));
        };
        let (git, project) = (self.git.bounded(), self.project_dir.clone());
        let agent = id.to_owned();
        let worktree = worktree::Worktree::from(&record);
        let (mut state, head) = tokio::task::spawn_blocking(move || {
            let state = git.state_of(&project, &agent, &worktree, fresh)?;
            let head = git.reference(&project, &format!("refs/heads/{}", worktree.branch));
            Ok::<_, RpcError>((state, head.ok().flatten()))
        })
        .await
        .map_err(|err| RpcError::from(WorktreeError::Failed(err.to_string())))??;
        // A local read can outlive replacement: never attach the replacement's facts to it.
        if self.node(id)?.worktree() != Some(record.clone()) {
            return Err(RpcError::new(code::NOT_FOUND, "Worktree identity changed"));
        }
        if let Some(facts) = self.worktree_facts(id, &record, head.as_deref()) {
            // U7371a: the draft flag is `gh`'s, read with the evidence, never worktrunk's.
            let draft = match &facts.evidence {
                Some((Evidence::Complete(read) | Evidence::Pending(read), _)) => read.draft,
                _ => None,
            };
            state.integrated = facts.integrated.then_some(true);
            state.evidence = facts
                .evidence
                .map(|(evidence, stale)| worktree_wiring::evidence_wire(evidence, stale));
            state.ci = facts.ci.map(|(value, stale)| WorktreeCi {
                state: match value.as_str() {
                    "passed" => WorktreeCiState::Passed,
                    "failed" => WorktreeCiState::Failed,
                    "running" => WorktreeCiState::Running,
                    "no-ci" => WorktreeCiState::NoCi,
                    "conflicts" => WorktreeCiState::Conflicts,
                    "error" => WorktreeCiState::Error,
                    _ => WorktreeCiState::Unknown,
                },
                stale,
            });
            state.pr = facts.pr.and_then(|(number, stale)| {
                std::num::NonZeroU64::new(number).map(|number| WorktreePr {
                    number,
                    stale,
                    draft,
                })
            });
        }
        Ok(state)
    }

    pub(super) fn worktree_facts(
        &self,
        id: &str,
        expected: &contracts::agent::Worktree,
        head: Option<&str>,
    ) -> Option<crate::worktrunk::Facts> {
        let record = self.node(id).ok()?.worktree()?;
        if &record != expected {
            return None;
        }
        self.worktrunk.facts_of(id, &record, head)
    }

    /// Keeps `state` for `id`, watches its Worktree, and asks Worktrunk for its facts once.
    pub(super) fn hold_worktree(
        &self,
        id: &str,
        record: contracts::agent::Worktree,
        state: WorktreeState,
    ) {
        let Some(me) = self.me.upgrade() else {
            return;
        };
        let watches = me.watch_worktree(id, &record);
        self.worktree_holds
            .kept
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(
                id.to_owned(),
                Kept {
                    record,
                    state,
                    _watches: watches,
                },
            );
        self.worktrunk.signal(&me);
        let holds = &self.worktree_holds;
        holds.started.get_or_init(|| {
            let weak = self.me.clone();
            tokio::spawn(worker(weak, holds.wake.clone(), self.worktrunk.published()));
        });
    }

    fn watch_worktree(
        self: &Arc<Self>,
        id: &str,
        record: &contracts::agent::Worktree,
    ) -> Vec<notify::RecommendedWatcher> {
        let root = PathBuf::from(&record.path);
        let root = root.canonicalize().unwrap_or(root);
        let common = self.project_dir.join(".git");
        let gitdir = std::fs::read_to_string(root.join(".git"))
            .ok()
            .and_then(|text| {
                text.strip_prefix("gitdir:")
                    .map(|dir| PathBuf::from(dir.trim()))
            });
        let mut watches = Vec::new();
        // The watcher's thread has no runtime; a ref change signals the collector from it.
        let runtime = tokio::runtime::Handle::current();
        let mut add = |dir: PathBuf, mode: notify::RecursiveMode, relevant: Relevant| {
            let (me, id, runtime) = (Arc::downgrade(self), id.to_owned(), runtime.clone());
            let watcher =
                notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
                    let Ok(event) = event else { return };
                    if event.kind.is_access() {
                        return;
                    }
                    let Some(me) = me.upgrade() else { return };
                    if let Some(cause) = event.paths.iter().find_map(|path| relevant(path)) {
                        me.worktree_holds.mark(&id);
                        if cause == Cause::Ref {
                            let _entered = runtime.enter();
                            me.worktrunk.signal(&me);
                        }
                    }
                })
                .and_then(|mut watcher| {
                    watcher.watch(&dir, mode)?;
                    Ok(watcher)
                });
            match watcher {
                Ok(watcher) => watches.push(watcher),
                Err(err) => eprintln!("worktree: cannot watch {}: {err}", dir.display()),
            }
        };
        let files = root.clone();
        add(
            root,
            notify::RecursiveMode::Recursive,
            Box::new(move |path| counts(&files, path).then_some(Cause::Files)),
        );
        if let Some(gitdir) = gitdir {
            add(
                gitdir,
                notify::RecursiveMode::NonRecursive,
                Box::new(|path| {
                    matches!(
                        path.file_name().and_then(|n| n.to_str()),
                        Some("index" | "HEAD")
                    )
                    .then_some(Cause::Index)
                }),
            );
        }
        let (branch, base) = (record.branch.clone(), record.base.clone());
        let refs = common.join("refs");
        add(
            refs,
            notify::RecursiveMode::Recursive,
            Box::new(move |path| {
                let text = path.to_string_lossy();
                (text.ends_with(&format!("refs/heads/{branch}"))
                    || text.ends_with(&format!("refs/heads/{base}"))
                    || text.contains("refs/remotes/"))
                .then_some(Cause::Ref)
            }),
        );
        add(
            common,
            notify::RecursiveMode::NonRecursive,
            Box::new(|path| {
                (path.file_name().and_then(|n| n.to_str()) == Some("packed-refs"))
                    .then_some(Cause::Ref)
            }),
        );
        watches
    }
}

type Relevant = Box<dyn Fn(&Path) -> Option<Cause> + Send>;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Cause {
    Files,
    Index,
    Ref,
}

/// One worker for every kept Worktree: it sleeps until a change is marked, waits for the changes to
/// settle, recomputes each marked Worktree once, and sends the state when it differs.
async fn worker(shared: Weak<Shared>, wake: Arc<Notify>, published: Arc<Notify>) {
    let mut repoll = false;
    loop {
        let signalled = tokio::select! {
            () = wake.notified() => false,
            () = published.notified() => true,
            () = tokio::time::sleep(PENDING), if repoll => true,
        };
        if signalled {
            let Some(shared) = shared.upgrade() else {
                return;
            };
            if repoll {
                shared.worktrunk.signal(&shared);
            }
            shared.worktree_holds.mark_all();
        }
        while tokio::time::timeout(QUIET, wake.notified()).await.is_ok() {}
        let Some(shared) = shared.upgrade() else {
            return;
        };
        let ids: Vec<String> = std::mem::take(
            &mut *shared
                .worktree_holds
                .dirty
                .lock()
                .unwrap_or_else(|e| e.into_inner()),
        )
        .into_iter()
        .collect();
        for id in ids {
            shared.recompute(&id).await;
        }
        repoll = shared
            .worktree_holds
            .kept
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .values()
            .any(|kept| pending(&kept.state));
    }
}

impl Shared {
    pub(super) async fn recompute(&self, id: &str) {
        let Some(record) = self.node(id).ok().and_then(|node| node.worktree()) else {
            self.worktree_holds
                .kept
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .remove(id);
            return;
        };
        // A change signal asked: the tool-call marker of RWM1a is no reason to answer from before it.
        let Ok(state) = self.compute_worktree_state(id, true).await else {
            return;
        };
        let changed = {
            let mut kept = self
                .worktree_holds
                .kept
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            match kept.get_mut(id) {
                Some(kept) if kept.record == record && kept.state != state => {
                    kept.state = state.clone();
                    true
                }
                _ => false,
            }
        };
        if changed {
            self.bus.emit(
                Actor::daemon(),
                EventData::AgentWorktreeState(Box::new(WorktreeStateEvent {
                    id: id.to_owned(),
                    state,
                })),
            );
        }
    }
}
