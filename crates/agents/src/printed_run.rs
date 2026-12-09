//! U7889: a click runs a command an Agent or Door printed, in a shell it owns.

use super::*;
use std::collections::BTreeMap;

impl Agents {
    /// U7889a: what Agent `id` printed as shell commands, read from its conversation record; none
    /// while it has no saved conversation.
    pub(super) fn printed_commands(&self, id: &str) -> Result<Vec<String>, RpcError> {
        self.printed_commands_read(id).map(|(commands, _)| commands)
    }

    /// TR8929e: as `printed_commands`, with the time of the read behind them.
    pub(super) fn printed_commands_read(
        &self,
        id: &str,
    ) -> Result<(Vec<String>, Option<u64>), RpcError> {
        let saved = self
            .shared
            .rail()
            .conversation(crate::rail::agent_id(id)?)?;
        match saved {
            Some((conversation, cwd)) => self
                .launcher
                .printed_commands_read(std::path::Path::new(&cwd), &conversation),
            None => Ok((Vec::new(), None)),
        }
    }

    /// U7889c: type `command` and Enter into a login shell of Agent `id` whose prompt is free, else
    /// into a new one in its Worktree, else its folder. Claiming the shell and choosing it are one
    /// step, so two quick calls never share a busy shell. Only a command the Agent printed runs.
    pub(super) async fn run_printed(
        &self,
        ctx: &Ctx,
        params: contracts::agent::RunPrintedParams,
    ) -> Result<Opened, RpcError> {
        let contracts::agent::RunPrintedParams { id, command } = params;
        let node = self.shared.rail().node(crate::rail::agent_id(&id)?)?;
        if !matches!(node.kind(), NodeKind::Agent | NodeKind::Workstream) {
            return Err(RpcError::new(
                code::INVALID_PARAMS,
                format!("{id} is neither an Agent nor a Workstream"),
            ));
        }
        if !self.printed_commands(&id)?.contains(&command) {
            return Err(RpcError::new(
                code::INVALID_PARAMS,
                "that command is not one the Agent printed",
            ));
        }
        let terminals = &self.shared.terminals;
        let target = match terminals.claim_free_shell(&id) {
            Some(free) => free,
            None => {
                let cwd = node
                    .worktree()
                    .map(|worktree| worktree.path)
                    .unwrap_or_else(|| self.project_dir().to_string_lossy().into_owned());
                let shell = self.shared.shell.clone();
                let opened = terminals
                    .spawn_shell_owned(
                        &cwd,
                        &shell,
                        &id,
                        BTreeMap::new(),
                        self.default_terminal_size(),
                    )
                    .await?;
                opened.id
            }
        };
        terminals
            .write(&target, format!("{command}\r").as_bytes())
            .await?;
        ctx.touch(contracts::Verb::Wrote, &format!("agent:{id}"))?;
        Ok(Opened {
            terminal_id: target,
        })
    }
}

impl Shared {
    /// OC8788d: Agent `id`'s transcript changed; send its printed commands when they differ from
    /// the last list sent. The read starts where the last one ended.
    pub(super) fn publish_printed(&self, id: &str, path: &std::path::Path) {
        if let Ok(Some((commands, read_at))) = self.rail_view.launcher.printed_changed_at(id, path)
        {
            self.bus.emit(
                Actor::daemon(),
                EventData::AgentPrintedCommands(Box::new(contracts::agent::PrintedCommandsEvent {
                    id: id.to_owned(),
                    commands,
                    read_at,
                })),
            );
        }
    }
}
