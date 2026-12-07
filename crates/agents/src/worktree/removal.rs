//! A34/U4461, G9: taking a Worktree's folder and branch away. Removal first retains the folder
//! and the branch tip, so a failed commit of the Rail can put both back.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use rpc::RpcError;

use super::saved::saved_ref;
use super::{Git, Listed, Worktree, canonical_path, failed};

#[cfg(test)]
#[path = "../../tests/scenarios/g9.rs"]
mod g9;

impl Git {
    /// A34/U4461: retain chosen Worktrees (including dirty and ignored files) and branch tips until
    /// the coordinated SQLite commit succeeds. A failed git command can then be retried.
    pub(crate) fn prepare_removal(
        &self,
        project: &Path,
        worktrees: &[Worktree],
    ) -> Result<Removal, RpcError> {
        let mut removal = Removal {
            git: self.clone(),
            project: project.to_owned(),
            entries: Vec::new(),
            removed: false,
        };
        let result = (|| {
            for worktree in worktrees.iter().filter(|worktree| !worktree.adopted) {
                let tip = self.made_tip(project, worktree)?;
                // G2542d: an enrolled directory is never moved aside; only its branch goes.
                if self.is_enrolled(&worktree.path) {
                    removal.entries.push((worktree.clone(), tip, None));
                    continue;
                }
                // AF8717b: the work is saved before its directory is moved away, in either scope
                // (AF8717j: no work leaves unsaved).
                self.save_work(project, worktree)?;
                let backup = if worktree.path.try_exists().map_err(failed)? {
                    // AF8717j: whatever branch the folder is on, or none; a lock goes first.
                    self.unlock(project, &worktree.path)?;
                    // G9's one-second budget excludes copying ignored build output. A sibling
                    // backup stays on the Worktree's filesystem, including external Worktrees.
                    validate_directory(&worktree.path)?;
                    let backup = tempfile::Builder::new()
                        .prefix(".roundup-removal-")
                        .tempdir_in(
                            worktree
                                .path
                                .parent()
                                .ok_or_else(|| failed("Worktree has no parent"))?,
                        )
                        .map_err(failed)?;
                    let saved = backup.path().join("worktree");
                    // Record ownership before moving: even a partial source deletion after a
                    // completed cross-device copy must retain the complete backup.
                    removal.entries.push((worktree.clone(), tip, Some(backup)));
                    retain_directory(&worktree.path, &saved, rename_directory)?;
                    continue;
                } else {
                    None
                };
                removal.entries.push((worktree.clone(), tip, backup));
            }
            Ok(())
        })();
        if let Err(err) = result {
            removal.restore(self, project)?;
            return Err(err);
        }
        Ok(removal)
    }

    /// IA8643d, IA8643e: take the Worktree off git's list at once and leave its directory
    /// renamed beside it, for `delete_aside` to delete later. The repository's write turn holds
    /// for the rename's `worktree prune` and the branch's deletion, never for the directory's
    /// size. `discard` is the user's word on unlanded work. `None` when no directory was set aside.
    pub fn remove_aside(
        &self,
        project: &Path,
        worktree: &Worktree,
        discard: bool,
    ) -> Result<Option<PathBuf>, RpcError> {
        self.remove_aside_tracked(project, worktree, discard, &AtomicBool::new(false))
    }

    /// `remove_aside`, with `saved` set once the work is saved (or none is to be), so a caller
    /// that sees it fail can tell the save from the delete (RM9142a).
    pub fn remove_aside_tracked(
        &self,
        project: &Path,
        worktree: &Worktree,
        discard: bool,
        saved: &AtomicBool,
    ) -> Result<Option<PathBuf>, RpcError> {
        if worktree.adopted || self.is_occupied(&worktree.path) {
            return Ok(None);
        }
        saved.store(discard, Ordering::Relaxed);
        let enrolled = self.is_enrolled(&worktree.path);
        if enrolled || !worktree.path.try_exists().map_err(failed)? {
            if discard {
                self.discard(project, worktree)?;
            } else {
                self.save_work(project, worktree)?;
                saved.store(true, Ordering::Relaxed);
                self.remove_landed(project, worktree)?;
            }
            return Ok(None);
        }
        self.refuse_in_fork()?;
        // The tip is read before the save: a branch that moves after it fails the delete below.
        let tip = self.made_tip(project, worktree)?;
        if !discard {
            self.save_work(project, worktree)?;
        }
        saved.store(true, Ordering::Relaxed);
        // AF8717j: whatever branch the folder is on, or none, or a folder git lost.
        let (entry, made) = self.listing(project, worktree)?;
        let aside = worktree
            .path
            .parent()
            .ok_or_else(|| failed("Worktree has no parent"))?
            .join(format!(
                ".roundup-removing-{}-{}",
                std::process::id(),
                ASIDE.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            ));
        rename_directory(&worktree.path, &aside).map_err(failed)?;
        let tip = self.deletable_tip(project, made.as_deref(), tip)?;
        let pruned = self
            .drop_worktree(project, &worktree.path, entry.as_ref())
            .and_then(|()| self.delete_made(project, made.as_deref(), tip.as_deref()));
        if let Err(err) = pruned {
            let _ = rename_directory(&aside, &worktree.path);
            return Err(err);
        }
        Ok(Some(aside))
    }

    pub fn remove_landed(&self, project: &Path, worktree: &Worktree) -> Result<(), RpcError> {
        self.refuse_in_fork()?;
        if worktree.adopted {
            return Ok(());
        }
        let expected = self.made_tip(project, worktree)?;
        self.remove_at_tip(project, worktree, expected.as_deref())
    }

    /// AF8717j: save, then take the folder off git's list and delete it, whatever branch it is
    /// on, and delete the branch roundup made at `expected`.
    fn remove_at_tip(
        &self,
        project: &Path,
        worktree: &Worktree,
        expected: Option<&str>,
    ) -> Result<(), RpcError> {
        self.save_work(project, worktree)?;
        if self.made_tip(project, worktree)?.as_deref() != expected {
            return Err(failed("Worktree branch changed during removal"));
        }
        if self.is_enrolled(&worktree.path) {
            return self.release_prepared(project, worktree, expected);
        }
        // A folder already gone loses only git's record of it.
        let (entry, made) = self.listing(project, worktree)?;
        let expected = self.deletable_tip(project, made.as_deref(), expected.map(str::to_owned))?;
        self.drop_worktree(project, &worktree.path, entry.as_ref())?;
        self.delete_made(project, made.as_deref(), expected.as_deref())
    }
}

/// AF8717j: the git steps that drop a folder roundup made, whatever it holds.
impl Git {
    /// AF8717j: unlock the folder git lists at `path` (a lock never keeps roundup's own folder).
    pub(super) fn unlock(&self, project: &Path, path: &Path) -> Result<(), RpcError> {
        if self
            .listed_at(project, path)?
            .is_some_and(|entry| entry.locked.is_some())
        {
            self.unlock_listed(project, path)?;
        }
        Ok(())
    }

    fn unlock_listed(&self, project: &Path, path: &Path) -> Result<(), RpcError> {
        // As git lists it: a gone folder's symlinked parent no longer resolves.
        let listed = self.listed_path(path);
        self.run(project, &["worktree", "unlock", &listed.to_string_lossy()])
            .map(drop)
            .map_err(failed)
    }

    /// AF8717j: what git lists for a folder roundup is about to drop: its entry, and the branch
    /// roundup made for it unless another folder has that branch checked out. Read before any
    /// write, so no read waits for the writers' turn and its deadline.
    pub(super) fn listing(
        &self,
        project: &Path,
        worktree: &Worktree,
    ) -> Result<(Option<Listed>, Option<String>), RpcError> {
        let path = self.listed_path(&worktree.path);
        let made = match self.made_branch(project, worktree)? {
            Some(made) => Some(made),
            None => self.unrecorded_branch(project, worktree)?,
        };
        let listed = self.listed(project)?;
        let made = made.filter(|made| {
            let short = made.trim_start_matches("refs/heads/");
            !listed
                .iter()
                .any(|entry| entry.path != path && entry.branch.as_deref() == Some(short))
        });
        Ok((listed.into_iter().find(|entry| entry.path == path), made))
    }

    /// AF8717l: the branch of an Agent spawned before the record existed: `roundup/agent-<id>`,
    /// once the work is saved, when its tip is the tip the save holds or lies on the Base. Never
    /// recorded, so no other branch is ever taken for roundup's.
    fn unrecorded_branch(
        &self,
        project: &Path,
        worktree: &Worktree,
    ) -> Result<Option<String>, RpcError> {
        let id = worktree.agent_key();
        let name = format!("refs/heads/roundup/agent-{id}");
        if worktree.branch != format!("roundup/agent-{id}") {
            return Ok(None);
        }
        let Some(tip) = self.reference(project, &name)? else {
            return Ok(None);
        };
        let on_base = self
            .run(
                project,
                &["merge-base", "--is-ancestor", &tip, &worktree.base],
            )
            .is_ok();
        let pinned = match self.reference(project, &saved_ref(&id))? {
            Some(saved) => {
                let subject = self
                    .run(project, &["log", "-1", "--format=%s", &saved])
                    .map_err(failed)?;
                let head = if subject == "roundup saved work" || subject == "roundup saved commits"
                {
                    self.run(project, &["rev-parse", &format!("{saved}^")])
                        .map_err(failed)
                        .map(Some)?
                } else {
                    Some(saved)
                };
                head.as_deref() == Some(tip.as_str())
            }
            None => false,
        };
        Ok((on_base || pinned).then_some(name))
    }

    /// The tip `delete_made` deletes at: the recorded one, else an unrecorded branch's tip now.
    fn deletable_tip(
        &self,
        project: &Path,
        made: Option<&str>,
        tip: Option<String>,
    ) -> Result<Option<String>, RpcError> {
        match (tip, made) {
            (None, Some(made)) => self.reference(project, made),
            (tip, _) => Ok(tip),
        }
    }

    /// Take the folder at `path` off git's list, lock and all, deleting what is left of it; a
    /// folder git does not list is deleted. `entry` is what git listed there.
    pub(super) fn drop_worktree(
        &self,
        project: &Path,
        path: &Path,
        entry: Option<&Listed>,
    ) -> Result<(), RpcError> {
        match entry {
            Some(entry) => {
                if entry.locked.is_some() {
                    self.unlock_listed(project, path)?;
                }
                let listed = self.listed_path(path);
                self.run(
                    project,
                    &["worktree", "remove", "--force", &listed.to_string_lossy()],
                )
                .map_err(failed)?;
            }
            None if self.exists(path) => std::fs::remove_dir_all(path).map_err(failed)?,
            None => {}
        }
        Ok(())
    }

    /// AF8717j: delete `branch`, the branch roundup made, at `tip`. The record of its name stays
    /// so an undo makes it again.
    pub(super) fn delete_made(
        &self,
        project: &Path,
        branch: Option<&str>,
        tip: Option<&str>,
    ) -> Result<(), RpcError> {
        if let (Some(branch), Some(tip)) = (branch, tip) {
            self.run(project, &["update-ref", "-d", branch, tip])
                .map_err(failed)?;
        }
        Ok(())
    }

    /// AF8717j: record that roundup made `branch` for the folder, under whatever name; only a
    /// branch so recorded is ever deleted. A symbolic ref outside `refs/heads/` holds the name.
    pub(super) fn record_made(
        &self,
        project: &Path,
        worktree: &Worktree,
        branch: &str,
    ) -> Result<(), RpcError> {
        self.run(project, &["symbolic-ref", &made_record(worktree), branch])
            .map(drop)
            .map_err(failed)
    }

    /// Drop the record `record_made` wrote, never the branch it names.
    pub(super) fn forget_made(&self, project: &Path, worktree: &Worktree) -> Result<(), RpcError> {
        self.run(
            project,
            &["update-ref", "--no-deref", "-d", &made_record(worktree)],
        )
        .map(drop)
        .map_err(failed)
    }

    /// The full name of the branch roundup made for the folder; `None` when nothing records one.
    pub(super) fn made_branch(
        &self,
        project: &Path,
        worktree: &Worktree,
    ) -> Result<Option<String>, RpcError> {
        let output = self
            .output(
                project,
                &["symbolic-ref", "-q", &made_record(worktree)],
                None,
            )
            .map_err(failed)?;
        match output.status.code() {
            Some(0) => Ok(Some(
                String::from_utf8_lossy(&output.stdout).trim().to_owned(),
            )),
            Some(1) => Ok(None),
            _ => Err(failed(String::from_utf8_lossy(&output.stderr).trim())),
        }
    }

    /// The commit the branch roundup made for the folder is at, if it is recorded and exists.
    pub(super) fn made_tip(
        &self,
        project: &Path,
        worktree: &Worktree,
    ) -> Result<Option<String>, RpcError> {
        match self.made_branch(project, worktree)? {
            Some(branch) => self.reference(project, &branch),
            None => Ok(None),
        }
    }
}

fn made_record(worktree: &Worktree) -> String {
    format!("refs/roundup/made/{}", worktree.agent_key())
}

static ASIDE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Delete a directory `remove_aside` set aside; a failure leaves a hidden sibling, never a Worktree.
pub fn delete_aside(aside: &Path) -> std::io::Result<()> {
    std::fs::remove_dir_all(aside)
}

pub(crate) struct Removal {
    git: Git,
    project: PathBuf,
    entries: Vec<(Worktree, Option<String>, Option<tempfile::TempDir>)>,
    removed: bool,
}

impl Removal {
    pub(crate) fn remove(&mut self, git: &Git, project: &Path) -> Result<(), RpcError> {
        for (worktree, tip, _) in &self.entries {
            git.remove_at_tip(project, worktree, tip.as_deref())?;
        }
        // The caller explicitly restores on storage failure. Otherwise Drop cleans backups
        // only after the coordinated commit has returned successfully.
        self.removed = true;
        Ok(())
    }

    pub(crate) fn restore(mut self, git: &Git, project: &Path) -> Result<(), RpcError> {
        self.restore_all(git, project)
    }

    fn restore_all(&mut self, git: &Git, project: &Path) -> Result<(), RpcError> {
        // Preparation can exhaust its budget after moving earlier Worktrees. Rollback
        // needs its own bounded budget to restore them instead of retaining every backup.
        let git = if git.deadline.is_some() {
            git.bounded()
        } else {
            git.clone()
        };
        self.removed = true;
        let mut errors = Vec::new();
        for (worktree, tip, backup) in self.entries.iter_mut().rev() {
            let mut moved_back = false;
            let result = (|| {
                // The record outlives the branch's deletion, so the branch's name is still known.
                if let (Some(tip), Some(reference)) =
                    (tip.as_ref(), git.made_branch(project, worktree)?)
                {
                    // A surviving ref may belong to an external writer; only recreate absent refs.
                    if git.reference(project, &reference)?.is_none() {
                        git.run(project, &["update-ref", &reference, tip, ""])
                            .map_err(failed)?;
                    }
                }
                let Some(backup) = backup.as_ref() else {
                    if let Some(tip) = tip
                        && git.is_enrolled(&worktree.path)
                    {
                        git.reattach_prepared(worktree, tip)?;
                    }
                    return Ok(());
                };
                let saved = backup.path().join("worktree");
                if !saved.try_exists().map_err(failed)? {
                    return Ok(());
                }
                if std::fs::symlink_metadata(&worktree.path).is_ok() {
                    return Err(failed("original Worktree path contains external files"));
                }
                let registered = git
                    .registered_worktrees(project)?
                    .iter()
                    .any(|(path, _)| *path == canonical_path(&worktree.path));
                if registered {
                    retain_directory(&saved, &worktree.path, rename_directory)?;
                    moved_back = true;
                } else {
                    // Rebuild git's administrative files away from the original path. No git
                    // command runs inside the retained directory, and Base never changes.
                    let staging = tempfile::tempdir().map_err(failed)?;
                    let checkout = staging.path().join("restore");
                    git.run(
                        project,
                        &[
                            "worktree",
                            "add",
                            "--force",
                            &checkout.to_string_lossy(),
                            &worktree.branch,
                        ],
                    )
                    .map_err(failed)?;
                    let registration = std::fs::read(checkout.join(".git")).map_err(failed)?;
                    // Replace the retained pointer before exposing the restored path. Removing
                    // a symlink here never writes through it to an external registration file.
                    let pointer = saved.join(".git");
                    std::fs::remove_file(&pointer).map_err(failed)?;
                    std::fs::OpenOptions::new()
                        .write(true)
                        .create_new(true)
                        .open(pointer)
                        .map_err(failed)?
                        .write_all(&registration)
                        .map_err(failed)?;
                    retain_directory(&saved, &worktree.path, rename_directory)?;
                    moved_back = true;
                    git.run(
                        project,
                        &["worktree", "repair", &worktree.path.to_string_lossy()],
                    )
                    .map_err(failed)?;
                }
                Ok(())
            })();
            if let Err(err) = result {
                if moved_back && let Some(kept) = backup.as_ref() {
                    // A git-registration repair can fail after the files moved back. Retain
                    // those files again so the reported backup remains directly recoverable.
                    let saved = kept.path().join("worktree");
                    if let Err(retain) = retain_directory(&worktree.path, &saved, rename_directory)
                    {
                        errors.push(format!(
                            "{retain}; Worktree files remain at {}",
                            worktree.path.display()
                        ));
                    }
                }
                if let Some(backup) = backup.take() {
                    let path = backup.keep();
                    errors.push(format!("{err}; Worktree backup kept at {}", path.display()));
                } else {
                    errors.push(err.to_string());
                }
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(failed(errors.join("; ")))
        }
    }
}

impl Drop for Removal {
    fn drop(&mut self) {
        if !self.removed {
            // Judgement can fail before remove is called. Restore those prepared moves too;
            // restore_all keeps and reports every backup it cannot safely restore.
            let git = self.git.clone();
            let project = self.project.clone();
            if let Err(err) = self.restore_all(&git, &project) {
                log::warn!("{err}");
            }
        }
    }
}

fn validate_directory(path: &Path) -> Result<(), RpcError> {
    use fs_more::directory::{DirectoryScanOptions, DirectoryScanner};
    for entry in DirectoryScanner::new(path, DirectoryScanOptions::default()) {
        let entry = entry.map_err(failed)?;
        let kind = entry.metadata().file_type();
        if !(kind.is_file() || kind.is_dir() || kind.is_symlink()) {
            return Err(failed(format!(
                "cannot retain special Worktree file {}",
                entry.path().display()
            )));
        }
    }
    Ok(())
}

fn rename_directory(from: &Path, to: &Path) -> std::io::Result<()> {
    // NOREPLACE closes the check/rename race with external writers, even an empty directory.
    rustix::fs::renameat_with(
        rustix::fs::CWD,
        from,
        rustix::fs::CWD,
        to,
        rustix::fs::RenameFlags::NOREPLACE,
    )
    .map_err(Into::into)
}

fn retain_directory(
    from: &Path,
    to: &Path,
    rename: impl FnOnce(&Path, &Path) -> std::io::Result<()>,
) -> Result<(), RpcError> {
    match rename(from, to) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::CrossesDevices => {
            use fs_more::directory::{
                DestinationDirectoryRule, DirectoryCopyOptions, DirectoryScanOptions,
                DirectoryScanner,
            };
            validate_directory(from)?;
            fs_more::directory::copy_directory(
                from,
                to,
                DirectoryCopyOptions {
                    destination_directory_rule: DestinationDirectoryRule::DisallowExisting,
                    ..DirectoryCopyOptions::default()
                },
            )
            .map_err(failed)?;
            // fs-more preserves regular-file modes and links, but creates directories with
            // default modes. Set directory modes after copying their contents, deepest first.
            let directories = DirectoryScanner::new(from, DirectoryScanOptions::default())
                .into_iter()
                .collect::<Result<Vec<_>, _>>()
                .map_err(failed)?;
            for entry in directories.iter().rev().filter(|e| e.metadata().is_dir()) {
                let relative = entry.path().strip_prefix(from).map_err(failed)?;
                std::fs::set_permissions(to.join(relative), entry.metadata().permissions())
                    .map_err(failed)?;
            }
            std::fs::remove_dir_all(from).map_err(failed)
        }
        Err(err) => Err(failed(err)),
    }
}
