//! A34/U4461, G9: taking a Worktree's folder and branch away. Removal first retains the folder
//! and the branch tip, so a failed commit of the Rail can put both back.

use std::io::Write;
use std::path::{Path, PathBuf};

use contracts::agent::RemoveScope;
use rpc::RpcError;

use super::{Git, Worktree, canonical_path, failed};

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
        scope: RemoveScope,
    ) -> Result<Removal, RpcError> {
        let mut removal = Removal {
            git: self.clone(),
            project: project.to_owned(),
            entries: Vec::new(),
            scope,
            removed: false,
        };
        let result = (|| {
            for worktree in worktrees.iter().filter(|worktree| !worktree.adopted) {
                let tip = self.reference(project, &format!("refs/heads/{}", worktree.branch))?;
                // G2542d: an enrolled directory is never moved aside; only its branch goes.
                if self.is_enrolled(&worktree.path) {
                    removal.entries.push((worktree.clone(), tip, None));
                    continue;
                }
                if scope == RemoveScope::This {
                    // AF8717b: the work is saved before its directory is moved away.
                    self.save_work(project, worktree)?;
                }
                let backup = if worktree.path.try_exists().map_err(failed)? {
                    let reference = format!("refs/heads/{}", worktree.branch);
                    let path = self.listed_path(&worktree.path);
                    let registered = self.registered_worktrees(project)?;
                    if !registered.iter().any(|(entry, branch)| {
                        *entry == path && branch.as_deref() == Some(&reference)
                    }) {
                        return Err(failed(
                            "recorded Worktree path is unregistered or belongs to another branch",
                        ));
                    }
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
        let enrolled = self.is_enrolled(&worktree.path);
        if worktree.adopted || enrolled || !worktree.path.try_exists().map_err(failed)? {
            if discard {
                self.discard(project, worktree)?;
            } else {
                self.save_work(project, worktree)?;
                self.remove_landed(project, worktree)?;
            }
            return Ok(None);
        }
        self.refuse_in_fork()?;
        // The tip is read before the save: a branch that moves after it fails the delete below.
        let reference = format!("refs/heads/{}", worktree.branch);
        let tip = self.reference(project, &reference)?;
        if !discard {
            self.save_work(project, worktree)?;
        }
        let path = self.listed_path(&worktree.path);
        match self
            .registered_worktrees(project)?
            .into_iter()
            .find(|(entry, _)| *entry == path)
        {
            Some((_, branch)) if branch.is_none() || branch.as_deref() == Some(&reference) => {}
            Some(_) => return Err(failed("recorded Worktree path belongs to another branch")),
            None => return Err(failed("recorded Worktree path is unregistered")),
        }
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
        let pruned = self
            .run(project, &["worktree", "prune"])
            .and_then(|_| match &tip {
                Some(tip) => self
                    .run(project, &["update-ref", "-d", &reference, tip])
                    .map(|_| ()),
                None => Ok(()),
            });
        if let Err(err) = pruned {
            let _ = rename_directory(&aside, &worktree.path);
            return Err(failed(err));
        }
        Ok(Some(aside))
    }

    pub fn remove_landed(&self, project: &Path, worktree: &Worktree) -> Result<(), RpcError> {
        self.refuse_in_fork()?;
        if worktree.adopted {
            return Ok(());
        }
        let reference = format!("refs/heads/{}", worktree.branch);
        let expected = self.reference(project, &reference)?;
        self.remove_at_tip(project, worktree, expected.as_deref(), RemoveScope::This)
    }

    fn remove_at_tip(
        &self,
        project: &Path,
        worktree: &Worktree,
        expected: Option<&str>,
        scope: RemoveScope,
    ) -> Result<(), RpcError> {
        let reference = format!("refs/heads/{}", worktree.branch);
        if scope == RemoveScope::This {
            self.save_work(project, worktree)?;
        }
        if self.reference(project, &reference)?.as_deref() != expected {
            return Err(failed("Worktree branch changed during removal"));
        }
        if self.is_enrolled(&worktree.path) {
            return self.release_prepared(project, worktree, expected);
        }
        let path = self.listed_path(&worktree.path);
        let registered = self
            .registered_worktrees(project)?
            .into_iter()
            .find(|(entry, _)| *entry == path);
        match registered {
            Some((_, branch)) if expected.is_some() && branch.as_deref() == Some(&reference) => {
                self.run(
                    project,
                    &["worktree", "remove", &worktree.path.to_string_lossy()],
                )
                .map_err(failed)?;
            }
            Some(_) => return Err(failed("recorded Worktree path belongs to another branch")),
            None if self.exists(&worktree.path) => {
                return Err(failed("recorded Worktree path is unregistered"));
            }
            None => {}
        }
        if let Some(expected) = expected {
            self.run(project, &["update-ref", "-d", &reference, expected])
                .map_err(failed)?;
        }
        Ok(())
    }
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
    scope: RemoveScope,
    removed: bool,
}

impl Removal {
    pub(crate) fn remove(&mut self, git: &Git, project: &Path) -> Result<(), RpcError> {
        for (worktree, tip, _) in &self.entries {
            git.remove_at_tip(project, worktree, tip.as_deref(), self.scope)?;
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
                let reference = format!("refs/heads/{}", worktree.branch);
                if let Some(tip) = tip {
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
                    .any(|(path, branch)| {
                        *path == canonical_path(&worktree.path)
                            && branch.as_deref() == Some(&reference)
                    });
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
                eprintln!("{err}");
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
