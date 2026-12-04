//! Git worktrees for Agents (G1/G2, `scenarios/worktrees.md`). The `git` command, run with
//! `std::process::Command` and no shell: `git worktree add` and `git branch` are the same
//! operations a user runs, and the user's own hooks and config apply (`docs/worktrees.md`).
//! `git2` is rejected there: a native dependency whose rebase reports conflicts differently.

use std::collections::HashMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, RwLock};
use std::time::{Duration, Instant};

use contracts::agent::WorktreeState;
use rpc::{RpcError, code};

/// What provisioning makes. `RailNode.worktree` (`contracts::agent::Worktree`) stores the same
/// three values as strings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Worktree {
    pub path: PathBuf,
    pub branch: String,
    pub base: String,
    /// G11: the user's own worktree; no path here deletes its directory, branch or commits (G12).
    pub adopted: bool,
}

#[derive(Clone, Debug)]
pub struct Provision {
    pub worktree: Worktree,
    pub commit: String,
    pub owner: String,
}

impl Provision {
    /// The branch existed before this plan, so no failure path may delete it (HU8).
    fn keeps_branch(&self) -> bool {
        self.owner.contains("/existing-")
    }
}

impl From<&contracts::agent::Worktree> for Worktree {
    fn from(record: &contracts::agent::Worktree) -> Self {
        Self {
            path: PathBuf::from(&record.path),
            branch: record.branch.clone(),
            base: record.base.clone(),
            adopted: record.adopted,
        }
    }
}

/// How long an App-facing operation's `git` commands may take together.
const BOUND: Duration = Duration::from_secs(3);

/// Runs one Project's `git`, one command at a time: `git worktree add` and the rest take the
/// repository's locks, and two Agents provisioned at once would otherwise fail on `index.lock`.
#[derive(Clone)]
pub struct Git {
    /// Resolves the `git` binary. A test prepends a wrapper's directory, with the real `PATH`
    /// after it, so every command the wrapper does not fake still reaches the real `git`.
    path: OsString,
    lock: Arc<(Mutex<bool>, Condvar)>,
    /// G2542: canonical paths of enrolled directories; removal and recovery retain them.
    enrolled: Arc<RwLock<Vec<PathBuf>>>,
    /// G2542c: directories a preparation is running in.
    busy: Arc<Mutex<Vec<PathBuf>>>,
    deadline: Option<Instant>,
    bound: Duration,
    forked: Arc<std::sync::atomic::AtomicBool>,
    /// MC30: the Machine the Project's folder is on; `None` is this Mac.
    machine: Arc<RwLock<Option<String>>>,
    host: Arc<RwLock<Option<Arc<dyn Machines>>>>,
    /// C7684d: files `repeat_scan` has read, over every scan this Git (and its readers) ran.
    scan_reads: Arc<std::sync::atomic::AtomicUsize>,
    /// CP5: the time one call-path trace has.
    call_limit: Duration,
    /// RA4: (build scripts and proc macros off, outgoing calls only) for Rust traces. Lean on, outgoing
    /// calls off: RA6's measurement cut time to the first answer by 93%, and incoming calls cost nothing.
    call_levers: (bool, bool),
    /// U7693: the time one remote-main call has, in place of 5 s (read) and 60 s (fetch).
    network_limit: Option<Duration>,
    /// U7960a: merge bases by (checkout, HEAD and reference commits).
    bases: Arc<Mutex<HashMap<(PathBuf, String), String>>>,
}

impl Git {
    pub fn from_env() -> Self {
        Self::with_path(std::env::var_os("PATH").unwrap_or_default())
    }

    pub fn with_path(path: impl Into<OsString>) -> Self {
        Self {
            path: path.into(),
            lock: Arc::new((Mutex::new(false), Condvar::new())),
            enrolled: Arc::new(RwLock::new(Vec::new())),
            busy: Arc::new(Mutex::new(Vec::new())),
            deadline: None,
            bound: BOUND,
            forked: Arc::default(),
            machine: Arc::default(),
            host: Arc::default(),
            scan_reads: Arc::default(),
            call_limit: call_paths::LIMIT,
            call_levers: (true, false),
            network_limit: None,
            bases: Arc::default(),
        }
    }

    /// Give each call-path trace `limit`, not the default: a test ends a silent server quickly.
    pub fn with_call_path_limit(mut self, limit: Duration) -> Self {
        self.call_limit = limit;
        self
    }

    /// Run Rust traces with the cost levers of RA4 on: a test reads how a reply names them.
    pub fn with_call_path_levers(mut self, lean: bool, outgoing_only: bool) -> Self {
        self.call_levers = (lean, outgoing_only);
        self
    }

    /// Give each remote-main call `limit`, not the default: a test ends a silent remote quickly.
    pub fn with_network_limit(mut self, limit: Duration) -> Self {
        self.network_limit = Some(limit);
        self
    }

    /// Give each `bounded` operation `bound`, not the default: a test that holds a command
    /// open while it observes something else must not race the product's budget.
    pub fn with_bound(mut self, bound: Duration) -> Self {
        self.bound = bound;
        self
    }

    pub(super) fn collection_permitted(&self, project: &Path) -> Result<bool, RpcError> {
        // wt's merge-tree probes can execute merge.<name>.driver. Refuse optional
        // enrichment rather than run a repository-configured executable.
        let output = self
            .output(
                project,
                &["config", "--get-regexp", r"^merge\..*\.driver$"],
                None,
            )
            .map_err(failed)?;
        match output.status.code() {
            Some(0) => Ok(false),
            Some(1) => Ok(true),
            _ => Err(failed("could not inspect configured merge drivers")),
        }
    }

    pub(super) fn read_until(&self, deadline: Instant) -> Self {
        Self {
            deadline: Some(deadline),
            ..self.reader()
        }
    }

    // Optional collection must never queue local git reads behind its own IO.
    pub(super) fn reader(&self) -> Self {
        Self {
            machine: self.machine.clone(),
            host: self.host.clone(),
            scan_reads: self.scan_reads.clone(),
            bases: self.bases.clone(),
            ..Self::with_path(self.path.clone())
        }
    }

    /// One budget covers lock acquisition and every command in an App-facing operation.
    pub(crate) fn bounded(&self) -> Self {
        Self {
            deadline: Some(Instant::now() + self.bound),
            ..self.clone()
        }
    }

    fn run(&self, project: &Path, args: &[&str]) -> Result<String, String> {
        let output = self.output(project, args, None)?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
            return Err(if stderr.is_empty() {
                format!("git {} failed", args.join(" "))
            } else {
                stderr
            });
        }
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
    }

    pub fn plan(&self, project: &Path, id: &str) -> Result<Provision, RpcError> {
        self.plan_on(project, id, None)
    }

    /// `plan`, on the caller's `branch` when given, which git must accept as a branch name.
    pub fn plan_on(
        &self,
        project: &Path,
        id: &str,
        branch: Option<&str>,
    ) -> Result<Provision, RpcError> {
        if let Some(branch) = branch {
            self.run(project, &["check-ref-format", "--branch", branch])
                .map_err(|_| invalid("bad_branch", branch))?;
        }
        let commit = self.run(project, &["rev-parse", "HEAD"]).map_err(|err| {
            if self.check_deadline().is_err() {
                failed(err)
            } else {
                invalid("not_a_git_project", project.display())
            }
        })?;
        let base = self
            .run(project, &["symbolic-ref", "--short", "HEAD"])
            .map_err(|err| {
                if self.check_deadline().is_err() {
                    failed(err)
                } else {
                    invalid("no_base", "HEAD is detached")
                }
            })?;
        let worktree = Worktree {
            path: worktree_path(project, id),
            branch: branch.map_or_else(|| format!("roundup/agent-{id}"), str::to_owned),
            base,
            adopted: false,
        };
        let branch_ref = format!("refs/heads/{}", worktree.branch);
        let existing = self.reference(project, &branch_ref)?;
        if self.exists(&worktree.path) || (existing.is_some() && branch.is_none()) {
            return Err(failed("provisioning destination already exists"));
        }
        if existing.is_some()
            && self
                .registered_worktrees(project)?
                .iter()
                .any(|(_, checked_out)| checked_out.as_deref() == Some(&branch_ref))
        {
            return Err(invalid("branch_checked_out", &worktree.branch));
        }
        let commit = existing.clone().unwrap_or(commit);
        // Provisioning can precede the first launch. A fresh ownership ref also prevents a
        // stale recovery plan from claiming a later reservation for the same Agent.
        let mut nonce = [0u8; 16];
        getrandom::fill(&mut nonce).map_err(RpcError::internal)?;
        let ownership: String = nonce.iter().map(|byte| format!("{byte:02x}")).collect();
        Ok(Provision {
            worktree,
            commit,
            owner: format!(
                "refs/roundup/provisioning/{id}/{}{ownership}",
                if existing.is_some() { "existing-" } else { "" }
            ),
        })
    }

    pub fn provision(&self, project: &Path, plan: &Provision) -> Result<Worktree, RpcError> {
        self.refuse_in_fork()?;
        let create_branch = if plan.keeps_branch() {
            format!(
                "verify refs/heads/{} {}\n",
                plan.worktree.branch, plan.commit
            )
        } else {
            format!(
                "create refs/heads/{} {}\n",
                plan.worktree.branch, plan.commit
            )
        };
        let input = format!(
            "start\n{create_branch}create {} {}\nprepare\ncommit\n",
            plan.owner, plan.commit
        );
        self.update_refs(project, &input)?;
        let result = (|| {
            self.run(
                project,
                &[
                    "worktree",
                    "add",
                    &plan.worktree.path.to_string_lossy(),
                    &plan.worktree.branch,
                ],
            )
            .map_err(failed)?;
            let exclude = self
                .run(project, &["rev-parse", "--git-path", "info/exclude"])
                .map_err(failed)?;
            exclude_worktrees(self, &project.join(exclude)).map_err(failed)?;
            Ok(plan.worktree.clone())
        })();
        if result.is_err() {
            if self.deadline.is_some() {
                self.bounded().recover(project, plan)?;
            } else {
                self.recover(project, plan)?;
            }
        }
        result
    }

    pub(super) fn reference(&self, dir: &Path, name: &str) -> Result<Option<String>, RpcError> {
        let output = self
            .output(dir, &["show-ref", "--verify", "--hash", name], None)
            .map_err(failed)?;
        if output.status.success() {
            return Ok(Some(String::from_utf8_lossy(&output.stdout).trim().into()));
        }
        if output.status.code() == Some(1) {
            return Ok(None);
        }
        // show-ref reports an absent exact ref as 128 on older Git versions.
        if !self
            .run(dir, &["for-each-ref", "--format=%(refname)", name])
            .map_err(failed)?
            .lines()
            .any(|line| line == name)
        {
            return Ok(None);
        }
        Err(failed(String::from_utf8_lossy(&output.stderr)))
    }

    fn update_refs(&self, project: &Path, input: &str) -> Result<(), RpcError> {
        let output = self
            .output(project, &["update-ref", "--stdin"], Some(input))
            .map_err(failed)?;
        if !output.status.success() {
            return Err(failed(String::from_utf8_lossy(&output.stderr)));
        }
        Ok(())
    }

    pub fn finish(&self, project: &Path, plan: &Provision) -> Result<(), RpcError> {
        self.refuse_in_fork()?;
        if let Some(owner) = self.reference(project, &plan.owner)? {
            if owner != plan.commit {
                return Err(failed("provisioning ownership changed"));
            }
            self.run(project, &["update-ref", "-d", &plan.owner, &plan.commit])
                .map_err(failed)?;
        }
        Ok(())
    }

    pub fn recover(&self, project: &Path, plan: &Provision) -> Result<(), RpcError> {
        self.refuse_in_fork()?;
        if self.is_enrolled(&plan.worktree.path) {
            return self.recover_prepared(project, plan);
        }
        let branch_ref = format!("refs/heads/{}", plan.worktree.branch);
        let branch = self.reference(project, &branch_ref)?;
        let owner = self.reference(project, &plan.owner)?;
        if owner.is_none() {
            if (branch.is_some() && !plan.keeps_branch()) || self.exists(&plan.worktree.path) {
                return Err(failed("unowned provisioning destination; preserving it"));
            }
            return Ok(());
        }
        if owner.as_deref() != Some(&plan.commit)
            || branch.as_ref().is_some_and(|head| head != &plan.commit)
        {
            return Err(failed(
                "provisioning ownership or branch changed; preserving it",
            ));
        }
        let expected_path = self.listed_path(&plan.worktree.path);
        let mut registered = false;
        for (path, reference) in self.registered_worktrees(project)? {
            if path == expected_path {
                if reference.as_deref() != Some(&branch_ref) {
                    return Err(failed("provisioning path belongs to another branch"));
                }
                registered = true;
            } else if reference.as_deref() == Some(&branch_ref) {
                return Err(failed("provisioning branch belongs to another path"));
            }
        }
        if self.exists(&plan.worktree.path) {
            if !registered {
                return Err(failed("provisioning path is not its registered Worktree"));
            }
            if !self
                .run(&plan.worktree.path, &["status", "--porcelain"])
                .map_err(failed)?
                .is_empty()
            {
                return Err(failed("unfinished Worktree has edits; preserving it"));
            }
        }
        if registered {
            self.run(
                project,
                &["worktree", "remove", &plan.worktree.path.to_string_lossy()],
            )
            .map_err(failed)?;
        }
        if branch.is_some() && !plan.keeps_branch() {
            self.run(project, &["update-ref", "-d", &branch_ref, &plan.commit])
                .map_err(failed)?;
        }
        self.finish(project, plan)
    }

    /// A22: the saved Worktree still names a real directory on its saved branch, checked against
    /// Git itself rather than trusted from the record. The directory's cleanliness is not this
    /// check's concern (resume never cares whether it is landed).
    pub fn verify_resumable(&self, project: &Path, worktree: &Worktree) -> Result<(), RpcError> {
        if !self.is_dir(&worktree.path) {
            return Err(WorktreeError::Missing(worktree.path.display().to_string()).into());
        }
        let branch_ref = format!("refs/heads/{}", worktree.branch);
        if self.reference(project, &branch_ref)?.is_none() {
            return Err(WorktreeError::BranchMissing(worktree.branch.clone()).into());
        }
        let expected_path = self.listed_path(&worktree.path);
        match self
            .registered_worktrees(project)?
            .into_iter()
            .find(|(path, _)| *path == expected_path)
        {
            Some((_, Some(reference))) if reference == branch_ref => Ok(()),
            Some((_, Some(_))) => Err(WorktreeError::Mismatched.into()),
            Some((_, None)) => Err(WorktreeError::Detached.into()),
            None => Err(WorktreeError::Unregistered.into()),
        }
    }

    /// G3: `ahead` and `behind` between the branch and its Base, and whether the Worktree has
    /// changes outside `.roundup/`. Runs no command that writes.
    pub fn state(&self, project: &Path, worktree: &Worktree) -> Result<WorktreeState, RpcError> {
        if !self.is_dir(&worktree.path) {
            return Err(WorktreeError::Missing(worktree.path.display().to_string()).into());
        }
        let range = format!("{}...refs/heads/{}", worktree.base, worktree.branch);
        let counts = self
            .run(project, &["rev-list", "--left-right", "--count", &range])
            .map_err(failed)?;
        let mut counts = counts.split_whitespace().map(|n| n.parse::<u32>());
        let (Some(Ok(behind)), Some(Ok(ahead))) = (counts.next(), counts.next()) else {
            return Err(failed("unreadable commit counts"));
        };
        Ok(WorktreeState {
            ci: None,
            pr: None,
            integrated: None,
            evidence: None,
            ahead,
            behind,
            dirty: self.dirty(worktree)?,
        })
    }

    /// Whether the Worktree has a staged, unstaged or untracked change outside `.roundup/`.
    fn dirty(&self, worktree: &Worktree) -> Result<bool, RpcError> {
        let status = self
            .run(
                &worktree.path,
                &[
                    "--no-optional-locks",
                    "status",
                    "--porcelain",
                    "-z",
                    "--untracked-files=all",
                ],
            )
            .map_err(failed)?;
        Ok(status
            .split('\0')
            .filter(|entry| !entry.is_empty())
            .any(|entry| !is_roundup_entry(entry)))
    }

    /// The entries the Worktree's directory changed, and the commits its branch holds that the
    /// Base lacks. A directory or branch already gone counts for none.
    pub fn unlanded(&self, project: &Path, worktree: &Worktree) -> Result<(usize, u64), RpcError> {
        let dirty = if self.exists(&worktree.path) {
            self.run(
                &worktree.path,
                &["status", "--porcelain", "-z", "--untracked-files=all"],
            )
            .map_err(failed)?
            .split('\0')
            .filter(|entry| !entry.is_empty() && !is_roundup_entry(entry))
            .count()
        } else {
            0
        };
        let ahead = match self.reference(project, &format!("refs/heads/{}", worktree.branch))? {
            Some(head) => self
                .run(
                    project,
                    &["rev-list", "--count", &format!("{}..{head}", worktree.base)],
                )
                .map_err(failed)?,
            None if !self.exists(&worktree.path) => "0".into(),
            None => return Err(failed("recorded Worktree branch is missing")),
        };
        let ahead = ahead.trim().parse().map_err(failed)?;
        Ok((dirty, ahead))
    }

    pub fn require_landed(&self, project: &Path, worktree: &Worktree) -> Result<(), RpcError> {
        if worktree.adopted {
            return Ok(());
        }
        let (dirty, ahead) = self.unlanded(project, worktree)?;
        if dirty != 0 || ahead != 0 {
            return Err(WorktreeError::Unlanded { dirty, ahead }.into());
        }
        Ok(())
    }

    /// G5: delete the Worktree's directory and branch whatever their state; a directory already
    /// gone is not an error, and only git's record of it is removed.
    pub fn discard(&self, project: &Path, worktree: &Worktree) -> Result<(), RpcError> {
        self.refuse_in_fork()?;
        if worktree.adopted {
            return Ok(());
        }
        if self.is_enrolled(&worktree.path) {
            return self.discard_prepared(project, worktree);
        }
        let reference = format!("refs/heads/{}", worktree.branch);
        let path = self.listed_path(&worktree.path);
        let registered = self
            .registered_worktrees(project)?
            .into_iter()
            .find(|(entry, _)| *entry == path);
        match registered {
            Some((_, branch)) if branch.is_none() || branch.as_deref() == Some(&reference) => {
                self.run(
                    project,
                    &[
                        "worktree",
                        "remove",
                        "--force",
                        &worktree.path.to_string_lossy(),
                    ],
                )
                .map_err(failed)?;
            }
            Some(_) => return Err(failed("recorded Worktree path belongs to another branch")),
            None if self.exists(&worktree.path) => {
                return Err(failed("recorded Worktree path is unregistered"));
            }
            None => {}
        }
        if let Some(head) = self.reference(project, &reference)? {
            self.run(project, &["update-ref", "-d", &reference, &head])
                .map_err(failed)?;
        }
        Ok(())
    }

    pub(super) fn registered_worktrees(
        &self,
        project: &Path,
    ) -> Result<Vec<(PathBuf, Option<String>)>, RpcError> {
        let listing = self
            .run(project, &["worktree", "list", "--porcelain", "-z"])
            .map_err(failed)?;
        Ok(listing
            .split("\0\0")
            .filter_map(|record| {
                let path = record
                    .split('\0')
                    .find_map(|value| value.strip_prefix("worktree "))?;
                let branch = record
                    .split('\0')
                    .find_map(|value| value.strip_prefix("branch "))
                    .map(str::to_owned);
                Some((self.listed_path(Path::new(path)), branch))
            })
            .collect())
    }
}

/// `path` as git lists it, even when the directory is gone: the nearest existing ancestor is
/// resolved (a symlinked temp directory) and the missing rest is appended.
pub(crate) fn canonical_path(path: &Path) -> PathBuf {
    if let Ok(resolved) = path.canonicalize() {
        return resolved;
    }
    match (path.parent(), path.file_name()) {
        (Some(parent), Some(name)) => canonical_path(parent).join(name),
        _ => path.to_owned(),
    }
}

fn worktree_path(project: &Path, id: &str) -> PathBuf {
    project
        .join(".roundup")
        .join("worktrees")
        .join(format!("agent-{id}"))
}

fn invalid(name: &str, detail: impl std::fmt::Display) -> RpcError {
    RpcError::new(code::INVALID_PARAMS, format!("{name}: {detail}"))
}

fn failed(detail: impl std::fmt::Display) -> RpcError {
    WorktreeError::Failed(detail.to_string()).into()
}

/// `cwd` mapped into `worktree_path`, the same subpath it was of `project`; `None` when `cwd` is
/// not under `project` at all (left for the usual cwd validation to reject).
pub fn map_cwd(project: &Path, cwd: &Path, worktree_path: &Path) -> Option<PathBuf> {
    let relative = cwd.strip_prefix(project).ok()?;
    Some(worktree_path.join(relative))
}

mod error;
mod exclude;
pub(crate) use error::{MISSING_REFUSAL, WorktreeError};
use exclude::exclude_worktrees;

mod adopt;
mod command;
mod remote;
pub use remote::Machines;
mod landing;

mod prepared;
mod removal;

mod call_paths;
mod ci_branch;
mod comparison;
mod hunks;
pub use hunks::{DiffInput, Hunk};
mod owned;
pub use owned::Starts;
mod remote_main;
mod repeat;
mod spots;
pub use spots::{MAX_SPOTS, PlacedSpot};

/// A `git status --porcelain` entry under `.roundup/`, which roundup writes and the user does not own.
fn is_roundup_entry(entry: &str) -> bool {
    entry
        .get(3..)
        .is_some_and(|path| path.starts_with(".roundup/"))
}
