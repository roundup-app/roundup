//! The start seam: one Engine's argv, env and the Terminal behind it.
#![deny(clippy::fn_params_excessive_bools, clippy::too_many_lines)]

use super::*;

impl Agents {
    /// Start Claude Code as `launch` says: its Origin, when its Terminal is recorded and how it asks
    /// for permission.
    pub(crate) async fn start(&self, launch: Launch<'_>) -> Result<terminal::Spawned, RpcError> {
        let Launch {
            id,
            attempt,
            cwd,
            origin,
            attach,
            permission,
            size,
            ..
        } = launch;
        let (resume, forking) = match origin {
            Origin::Fresh => (None, false),
            Origin::Resume(conversation) => (Some(conversation), false),
            Origin::Offshoot(conversation) => (Some(conversation), true),
        };
        let launcher = if forking {
            self.launcher.forking()
        } else {
            self.launcher.clone()
        };
        let node = self.shared.rail().node(crate::rail::agent_id(id)?)?;
        let adapter = models::adapter(node.engine().as_deref())?;
        if adapter != models::Adapter::ClaudeCode {
            return self
                .start_tui(adapter, &node, launch, resume.is_some())
                .await;
        }
        let launcher = launcher.on_machine(
            node.machine().as_deref(),
            Arc::clone(&self.shared.terminals),
        );
        let role = match node.kind() {
            NodeKind::Workstream => Role::Door,
            _ => Role::Agent,
        };
        let pair = LaunchFacts {
            naming_guide: self.shared.wiring.naming()?.guide,
            permission,
            model: node.model(),
            effort: node.effort(),
            mcp_off: !models::mcp_on(
                self.shared.mcp_env.as_deref(),
                self.shared.rail().get_mcp()?.on,
            ),
            lean: Launcher::load_lean(&self.dir, id)?,
            start_settings: Launcher::load_start_settings(&self.dir, id)?,
        };
        let started = attempt.to_owned();
        let adopted = node
            .worktree()
            .filter(|worktree| worktree.adopted)
            .map(|worktree| PathBuf::from(worktree.path));
        let (argv, env, unset) = launcher
            .launch_on(&claude_code::Request {
                folders: claude_code::Folders {
                    project: self.project_dir(),
                    data: &self.dir,
                    adopted: adopted.as_deref(),
                },
                id,
                attempt,
                cwd,
                resume,
                role,
                facts: &pair,
            })
            .await?;
        self.retain_worktree(id).await?;
        let spawned = self
            .spawn_behind(
                id,
                TerminalSpawn {
                    cwd: cwd.to_string_lossy().into_owned(),
                    command: Some(argv),
                    env,
                    unset,
                    cols: size.0,
                    rows: size.1,
                    machine: node.machine(),
                },
                attach,
            )
            .await?;
        self.shared.watch_channel(id, &started);
        if role == Role::Door
            && let Some(marker) = claude_code::settings_marker(&self.dir, id)
        {
            self.shared
                .scan_door(id, marker.to_string_lossy().into_owned())?;
        }
        Ok(spawned)
    }

    /// OA2, CA2: start a TUI Adapter's program as `launch` says. Its launch carries the opening
    /// prompt, and the vendor offers no resume, permission mode or Machine seam to pass on.
    async fn start_tui(
        &self,
        adapter: models::Adapter,
        node: &RailNode,
        launch: Launch<'_>,
        resume: bool,
    ) -> Result<terminal::Spawned, RpcError> {
        let Launch {
            id,
            attempt,
            cwd,
            attach,
            size,
            prompt,
            ..
        } = launch;
        let mcp = models::mcp_on(
            self.shared.mcp_env.as_deref(),
            self.shared.rail().get_mcp()?.on,
        );
        let (data, id_text, cwd_path) = (self.dir.clone(), id.to_owned(), cwd.to_owned());
        let (prompt, machine) = (prompt.map(str::to_owned), node.machine());
        let (model, effort) = (node.model(), node.effort());
        let rup = self.launcher.rup().to_owned();
        let (argv, env) = tokio::task::spawn_blocking(move || {
            if adapter == models::Adapter::Codex {
                return codex::launch(&codex::Request {
                    id: &id_text,
                    cwd: &cwd_path,
                    prompt: prompt.as_deref(),
                    model: model.as_deref(),
                    effort: effort.as_deref(),
                    mcp,
                    rup: &rup,
                    resume,
                    machine: machine.as_deref(),
                });
            }
            opencode::launch(&opencode::Request {
                data: &data,
                id: &id_text,
                cwd: &cwd_path,
                prompt: prompt.as_deref(),
                model: model.as_deref(),
                mcp,
                rup: &rup,
                resume,
                machine: machine.as_deref(),
            })
        })
        .await
        .map_err(RpcError::internal)??;
        self.retain_worktree(id).await?;
        let spawned = self
            .spawn_behind(
                id,
                TerminalSpawn {
                    cwd: cwd.to_string_lossy().into_owned(),
                    command: Some(argv),
                    env,
                    unset: Vec::new(),
                    cols: size.0,
                    rows: size.1,
                    machine: None,
                },
                attach,
            )
            .await?;
        self.shared.watch_channel(id, attempt.as_str());
        Ok(spawned)
    }
}
