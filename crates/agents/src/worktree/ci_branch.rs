//! HU19: a CI Agent's pushed branch read as Changes. The branch is fetched from `origin` into a
//! ref roundup owns and read from there; no Worktree, no checkout, no file of the Project changes.

use std::path::Path;
use std::time::Duration;

use contracts::agent::{CompareTarget, FileComparison, OwnedGroup};
use rpc::RpcError;

use super::Git;
use super::{failed, invalid};

const FETCH_LIMIT: Duration = Duration::from_secs(60);

impl Git {
    /// The branch's changes against its merge base with the default branch.
    pub fn ci_branch_group(
        &self,
        project: &Path,
        agent: &str,
        branch: &str,
    ) -> Result<OwnedGroup, RpcError> {
        let (reference, base, name) = self.fetch_ci_branch(project, agent, branch)?;
        Ok(OwnedGroup {
            repo: project.display().to_string(),
            checkout: project.display().to_string(),
            branch: branch.to_owned(),
            base: name,
            files: self.files_against(project, &base, Some(&reference))?,
        })
    }

    /// One file of the branch against the same merge base.
    pub fn compare_ci_file(
        &self,
        project: &Path,
        agent: &str,
        branch: &str,
        path: &str,
    ) -> Result<FileComparison, RpcError> {
        let (reference, base, _) = self.fetch_ci_branch(project, agent, branch)?;
        self.compare_file_at(
            project,
            path,
            CompareTarget::Branch,
            Some(&base),
            &reference,
        )
    }

    /// Fetch `branch` into `refs/roundup/changes/<agent>`: that ref, its merge base with the
    /// default branch, and the default branch's name.
    fn fetch_ci_branch(
        &self,
        project: &Path,
        agent: &str,
        branch: &str,
    ) -> Result<(String, String, String), RpcError> {
        let reference = format!(
            "refs/roundup/changes/{}",
            agent.replace(|c: char| !c.is_ascii_alphanumeric() && c != '-', "_")
        );
        if branch.starts_with('-')
            || self
                .run(
                    project,
                    &["check-ref-format", &format!("refs/heads/{branch}")],
                )
                .is_err()
        {
            return Err(invalid("unsafe_branch", "not a branch name"));
        }
        self.network(
            project,
            &[
                "-c",
                "gc.auto=0",
                "-c",
                "maintenance.auto=false",
                "fetch",
                "--no-tags",
                "--no-write-fetch-head",
                "--no-recurse-submodules",
                "origin",
                &format!("+refs/heads/{branch}:{reference}"),
            ],
            FETCH_LIMIT,
        )?;
        let (name, default) = self
            .default_branch(project)
            .ok_or_else(|| failed("no default branch"))?;
        let base = self
            .run(project, &["merge-base", &default, &reference])
            .map_err(failed)?;
        Ok((reference, base, name))
    }
}
