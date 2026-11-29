use super::*;
use crate::worktree::WorktreeError;

impl Agents {
    /// HU8: the Worktree on `branch` for `id`, whatever the Project's `worktrees` setting. A
    /// Worktree an Agent already holds on `branch` is the node's too, and comes back with no
    /// `made` value, so a failed start discards nothing that is shared.
    pub(super) async fn provision_branch(
        &self,
        id: &str,
        cwd: &Path,
        branch: &str,
    ) -> Result<(PathBuf, Option<worktree::Worktree>), RpcError> {
        self.shared
            .rail()
            .closed_recovery_ready(Some(crate::rail::agent_id(id)?))?;
        let held = self
            .shared
            .rail()
            .tree()?
            .into_iter()
            .filter_map(|node| node.worktree())
            .find(|held| held.branch == branch);
        if let Some(held) = held {
            if !self.shared.git.is_dir(Path::new(&held.path)) {
                return Err(WorktreeError::Missing(held.path).into());
            }
            self.shared
                .rail()
                .set_worktree(crate::rail::agent_id(id)?, &held)?;
            return Ok((PathBuf::from(held.path), None));
        }
        let (mapped, made) = self.provision_on(id, cwd, Some(branch)).await?;
        Ok((mapped, Some(made)))
    }
}
