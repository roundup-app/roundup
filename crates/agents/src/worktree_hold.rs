//! OC8788a: the Daemon holds each Agent's Worktree state and recomputes it only when that
//! Worktree's files, index or refs change, then sends it as an Event. WF8928a, WF8928b: each change
//! carries what moved to the Worktree's fold, which reads only that.
use super::*;
use crate::file_stream::{self, Handle, Scope};
use crate::pr_checks::Evidence;
use crate::worktree::{Changes, Fold, WorktreeError};
use contracts::agent::{WorktreeCi, WorktreeCiState, WorktreePr, WorktreeStateEvent};
use tokio::sync::Notify;

/// Changes arriving within this window recompute once.
const QUIET: Duration = Duration::from_millis(250);
/// While a forge fact is still pending, Worktrunk is asked again this often.
const PENDING: Duration = Duration::from_secs(60);

struct Kept {
    record: contracts::agent::Worktree,
    state: WorktreeState,
    /// None where `git2` cannot read the repository: `Git::state_of` reads it then.
    fold: Option<Arc<Mutex<Fold>>>,
    _watches: Vec<Handle>,
}

#[derive(Default)]
pub(super) struct Holds {
    kept: Mutex<HashMap<String, Kept>>,
    dirty: Mutex<HashMap<String, Changes>>,
    /// The worker's wake, kept once it runs.
    wake: Arc<Notify>,
    started: std::sync::OnceLock<()>,
    /// The Project's refs, watched once for every kept Worktree.
    refs: std::sync::OnceLock<Vec<Handle>>,
    /// The first Worktree `git2` could not read, logged once.
    unfolded: std::sync::OnceLock<()>,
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

    /// Notes what moved in `id`'s Worktree, for the worker to fold.
    pub(super) fn mark(&self, id: &str, moved: impl FnOnce(&mut Changes)) {
        moved(
            self.dirty
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .entry(id.to_owned())
                .or_default(),
        );
        self.wake.notify_one();
    }

    /// A change the worker has not recomputed yet: a read settles it first, so it never answers
    /// from before a change the Daemon already saw.
    pub(super) fn take_dirty(&self, id: &str) -> Option<Changes> {
        self.dirty
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(id)
    }

    /// WF8928b: marks the refs of each kept Worktree whose branch or Base the ref at `path` is,
    /// or of every one for a remote ref or `packed-refs`; says whether it marked any.
    fn mark_ref(&self, path: &Path, packed: bool) -> bool {
        let text = path.to_string_lossy();
        let touched: Vec<String> = self
            .kept
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .filter(|(_, kept)| {
                packed
                    || text.contains("refs/remotes/")
                    || text.ends_with(&format!("refs/heads/{}", kept.record.branch))
                    || text.ends_with(&format!("refs/heads/{}", kept.record.base))
            })
            .map(|(id, _)| id.clone())
            .collect();
        for id in &touched {
            self.mark(id, |changes| changes.refs = true);
        }
        !touched.is_empty()
    }

    fn fold_of(&self, id: &str, record: &contracts::agent::Worktree) -> Option<Arc<Mutex<Fold>>> {
        self.kept
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(id)
            .filter(|kept| &kept.record == record)
            .and_then(|kept| kept.fold.clone())
    }

    /// Whether `id`'s kept state is folded in process.
    pub(super) fn folded(&self, id: &str, record: &contracts::agent::Worktree) -> bool {
        self.fold_of(id, record).is_some()
    }

    /// Reads `id`'s Worktree with `git` from now on.
    fn unfold(&self, id: &str) {
        if let Some(kept) = self
            .kept
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get_mut(id)
        {
            kept.fold = None;
        }
    }

    fn keep(&self, id: &str, kept: Kept) {
        self.kept
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(id.to_owned(), kept);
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
            self.mark(&id, |_| {});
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

/// How a state read reaches git.
enum Read {
    /// WF8928: folds what moved into the Worktree's fold, then answers from it.
    Fold(Arc<Mutex<Fold>>, Changes),
    /// `Git::state_of`, where `git2` cannot read the repository; `fresh` runs git whatever moved.
    Git { fresh: bool },
}

fn joined(err: tokio::task::JoinError) -> RpcError {
    WorktreeError::Failed(err.to_string()).into()
}

impl Shared {
    /// The first read of `id`'s Worktree: its fold, opened in full, or `git` where `git2` cannot
    /// read it, which is logged once.
    pub(super) async fn first_worktree_state(
        &self,
        id: &str,
        fresh: bool,
    ) -> Result<(WorktreeState, Option<Arc<Mutex<Fold>>>), RpcError> {
        let Some(record) = self.node(id)?.worktree() else {
            return Err(RpcError::new(code::NOT_FOUND, format!("no_worktree: {id}")));
        };
        let (git, worktree) = (self.git.clone(), worktree::Worktree::from(&record));
        let opened = tokio::task::spawn_blocking(move || git.fold(&worktree))
            .await
            .map_err(joined)?;
        match opened {
            Ok(fold) => {
                let fold = Arc::new(Mutex::new(fold));
                let read = Read::Fold(fold.clone(), Changes::default());
                Ok((self.compute_worktree_state(id, read).await?, Some(fold)))
            }
            Err(why) => {
                self.worktree_holds.unfolded.get_or_init(|| {
                    log::warn!(
                        "worktree fold: git2 cannot read {}: {why}; git reads it",
                        record.path
                    );
                });
                let state = self.compute_worktree_state(id, Read::Git { fresh }).await?;
                Ok((state, None))
            }
        }
    }

    /// The fold's state and branch tip once it folded `changes`; none, and `git` reads the
    /// Worktree from then on, when `git2` failed.
    async fn folded(
        &self,
        id: &str,
        record: &contracts::agent::Worktree,
        fold: Arc<Mutex<Fold>>,
        changes: Changes,
    ) -> Result<Option<(WorktreeState, Option<String>)>, RpcError> {
        let folded = tokio::task::spawn_blocking(move || {
            let mut fold = fold.lock().unwrap_or_else(|e| e.into_inner());
            fold.apply(&changes)
                .map(|()| (fold.state(), fold.branch_tip()))
        })
        .await
        .map_err(joined)?;
        Ok(folded
            .inspect_err(|err| {
                log::warn!("worktree fold: {}: {err}; git reads it", record.path);
                self.worktree_holds.unfold(id);
            })
            .ok())
    }

    /// G3: the Worktree's state from git and Worktrunk's kept facts. Reads only; starts no `wt`.
    async fn compute_worktree_state(
        &self,
        id: &str,
        read: Read,
    ) -> Result<WorktreeState, RpcError> {
        let record = self.node(id)?.worktree();
        let Some(record) = record else {
            return Err(RpcError::new(code::NOT_FOUND, format!("no_worktree: {id}")));
        };
        let (folded, fresh) = match read {
            Read::Fold(fold, changes) => (self.folded(id, &record, fold, changes).await?, true),
            Read::Git { fresh } => (None, fresh),
        };
        let (mut state, head) = match folded {
            Some(folded) => folded,
            None => {
                let (git, project) = (self.git.bounded(), self.project_dir.clone());
                let agent = id.to_owned();
                let worktree = worktree::Worktree::from(&record);
                tokio::task::spawn_blocking(move || {
                    let state = git.state_of(&project, &agent, &worktree, fresh)?;
                    let head = git.reference(&project, &format!("refs/heads/{}", worktree.branch));
                    Ok::<_, RpcError>((state, head.ok().flatten()))
                })
                .await
                .map_err(joined)??
            }
        };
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
        fold: Option<Arc<Mutex<Fold>>>,
    ) {
        let Some(me) = self.me.upgrade() else {
            return;
        };
        let watches = me.watch_worktree(id, &record);
        self.worktree_holds.refs.get_or_init(|| me.watch_refs());
        self.worktree_holds.keep(
            id,
            Kept {
                record,
                state,
                fold,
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
    ) -> Vec<Handle> {
        let root = PathBuf::from(&record.path);
        let root = root.canonicalize().unwrap_or(root);
        let gitdir = std::fs::read_to_string(root.join(".git"))
            .ok()
            .and_then(|text| {
                text.strip_prefix("gitdir:")
                    .map(|dir| PathBuf::from(dir.trim()))
            });
        let stream = file_stream::shared();
        let (me, mark_id, files) = (Arc::downgrade(self), id.to_owned(), root.clone());
        let mut watches = vec![stream.register(&root, Scope::Tree, move |change| {
            if counts(&files, &change.path)
                && let Some(me) = me.upgrade()
            {
                me.worktree_holds.mark(&mark_id, |changes| {
                    if change.rescan {
                        changes.rescan = true;
                    } else {
                        changes.paths.insert(change.path.clone());
                    }
                });
            }
        })];
        if let Some(gitdir) = gitdir {
            let (me, mark_id, dir) = (Arc::downgrade(self), id.to_owned(), gitdir.clone());
            watches.push(stream.register(&gitdir, Scope::Folder, move |change| {
                let name = change.path.file_name().and_then(|n| n.to_str());
                if matches!(name, Some("index" | "HEAD"))
                    && change.path.parent() == Some(dir.as_path())
                    && let Some(me) = me.upgrade()
                {
                    me.worktree_holds.mark(&mark_id, |changes| match name {
                        Some("index") => changes.index = true,
                        _ => changes.refs = true,
                    });
                }
            }));
        }
        watches
    }

    /// One watch of the Project's refs for every kept Worktree: a change marks each whose branch
    /// or base moved, or all of them for a remote ref.
    fn watch_refs(self: &Arc<Self>) -> Vec<Handle> {
        let common = self.project_dir.join(".git");
        // The watcher's thread has no runtime; a ref change signals the collector from it.
        let runtime = tokio::runtime::Handle::current();
        let stream = file_stream::shared();
        let react = |me: Weak<Shared>, runtime: tokio::runtime::Handle, packed: bool| {
            move |change: &file_stream::Change| {
                let Some(me) = me.upgrade() else { return };
                if !me.worktree_holds.mark_ref(&change.path, packed) {
                    return;
                }
                let _entered = runtime.enter();
                me.worktrunk.signal(&me);
            }
        };
        vec![
            stream.register(
                &common.join("refs"),
                Scope::Tree,
                react(self.me.clone(), runtime.clone(), false),
            ),
            stream.register(&common, Scope::Folder, {
                let packed = react(self.me.clone(), runtime, true);
                move |change| {
                    if change.path.file_name().and_then(|n| n.to_str()) == Some("packed-refs") {
                        packed(change);
                    }
                }
            }),
        ]
    }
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
        let marked = std::mem::take(
            &mut *shared
                .worktree_holds
                .dirty
                .lock()
                .unwrap_or_else(|e| e.into_inner()),
        );
        for (id, changes) in marked {
            shared.recompute(&id, changes).await;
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
    pub(super) async fn recompute(&self, id: &str, changes: Changes) {
        let Some(record) = self.node(id).ok().and_then(|node| node.worktree()) else {
            self.worktree_holds
                .kept
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .remove(id);
            return;
        };
        // A change signal asked: the tool-call marker of RWM1a is no reason to answer from before it.
        let read = match self.worktree_holds.fold_of(id, &record) {
            Some(fold) => Read::Fold(fold, changes),
            None => Read::Git { fresh: true },
        };
        let Ok(state) = self.compute_worktree_state(id, read).await else {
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

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn folded(holds: &Holds) {
        let marked = std::mem::take(&mut *holds.dirty.lock().unwrap());
        for (id, changes) in marked {
            let fold = holds.kept.lock().unwrap()[&id].fold.clone().unwrap();
            fold.lock().unwrap().apply(&changes).unwrap();
        }
    }

    #[test]
    fn wf8928b_ref_move_refolds_one_branch() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let repo = worktree::repository(&root.join("project"));
        let holds = Holds::default();
        for name in ["a", "b"] {
            let path = root.join(name);
            repo.worktree(name, &path, None).unwrap();
            let record = contracts::agent::Worktree {
                path: path.to_string_lossy().into_owned(),
                branch: name.into(),
                base: "main".into(),
                adopted: false,
            };
            let fold = worktree::Git::with_path("")
                .fold(&worktree::Worktree::from(&record))
                .unwrap();
            let kept = Kept {
                record,
                state: fold.state(),
                fold: Some(Arc::new(Mutex::new(fold))),
                _watches: Vec::new(),
            };
            holds.keep(name, kept);
        }
        let edited = root.join("a/edited.txt");
        std::fs::write(&edited, "x").unwrap();
        holds.mark("a", |changes| {
            changes.paths.insert(edited);
        });
        folded(&holds);
        let fold = |name: &str| holds.kept.lock().unwrap()[name].fold.clone().unwrap();
        let (a, b) = (fold("a"), fold("b"));
        let before = (a.lock().unwrap().reads(), b.lock().unwrap().reads());

        let tip = repo
            .find_reference("refs/heads/a")
            .unwrap()
            .peel_to_commit()
            .unwrap();
        let who = git2::Signature::now("t", "t@t").unwrap();
        repo.commit(
            Some("refs/heads/a"),
            &who,
            &who,
            "a",
            &tip.tree().unwrap(),
            &[&tip],
        )
        .unwrap();
        assert!(holds.mark_ref(&root.join("project/.git/refs/heads/a"), false));
        let marked: Vec<String> = holds.dirty.lock().unwrap().keys().cloned().collect();
        assert_eq!(marked, ["a"]);
        folded(&holds);

        let (a, b) = (a.lock().unwrap(), b.lock().unwrap());
        let read = a.reads();
        assert_eq!(read.counts, before.0.counts + 1);
        assert_eq!((read.paths, read.scans), (before.0.paths, before.0.scans));
        assert_eq!(b.reads(), before.1);
        assert_eq!((a.state().ahead, a.state().dirty), (1, true));
        assert_eq!((b.state().ahead, b.state().dirty), (0, false));
    }
}
