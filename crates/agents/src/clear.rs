use super::*;

impl Agents {
    /// SCL8673a: why a Door may not clear Agent `node` as finished work; `None` when it may. Stored
    /// records and the Worktree's git state only: it starts and stops nothing.
    pub async fn clear_refusal(
        &self,
        node: &RailNode,
    ) -> Result<Option<contracts::workstream::ClearRefusal>, RpcError> {
        use contracts::workstream::ClearRefusal;
        let Some(status) = node.status() else {
            return Ok(Some(ClearRefusal::NotFinished));
        };
        match status.kind {
            Kind::Idle | Kind::Done => {}
            Kind::NeedsYou | Kind::Blocked => return Ok(Some(ClearRefusal::Asking)),
            Kind::Working | Kind::Error => return Ok(Some(ClearRefusal::NotFinished)),
        }
        let Some(worktree) = node.worktree() else {
            return Ok(None);
        };
        let git = self.shared.git.bounded();
        let project = self.shared.project_dir.clone();
        let worktree = worktree::Worktree::from(&worktree);
        let (dirty, ahead) = tokio::task::spawn_blocking(move || git.unlanded(&project, &worktree))
            .await
            .map_err(RpcError::internal)??;
        Ok((dirty != 0 || ahead != 0).then_some(ClearRefusal::Unlanded))
    }

    /// SCL8673b: stop each of `ids` (finished, so nothing is lost) and retain their removal under
    /// `operation` for `rail.restore`. A landed Worktree stays on disk with its record.
    pub async fn clear_reversible<T: Send + 'static>(
        &self,
        actor: Actor,
        ids: Vec<String>,
        operation: &str,
        apply: impl FnOnce(&rusqlite::Transaction, &mut Removal) -> Result<T, RpcError> + Send + 'static,
    ) -> Result<(Removal, T), RpcError> {
        for id in &ids {
            self.shared
                .end_with(
                    actor.clone(),
                    id,
                    Ending::StopForRemoval,
                    RailPublication::Coordinator,
                )
                .await?;
        }
        self.retain_with(actor, ids, operation, true, false, apply)
            .await
            .map(|(removal, out, _)| (removal, out))
    }
}
