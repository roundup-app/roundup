//! A12a: an Agent's Terminal owner record survives the Daemon, and a reopened `Agents` attaches
//! it again instead of reporting the Agent `done`. Attaching launches nothing and sends no input.
use super::*;

/// One Agent's record: the Attempt it belongs to, and the owner verified at attachment.
#[derive(serde::Serialize, serde::Deserialize)]
struct Stored {
    attempt: Ordinal,
    /// The core's id for the Agent's Terminal, and what a reattach needs besides it.
    core_id: String,
    cwd: String,
    cols: u16,
    rows: u16,
    program: String,
    #[serde(default)]
    input_started: bool,
    #[serde(default)]
    inbox: Option<PathBuf>,
    /// The socket the retained program's hooks and MCP inherited as `RUPD_SOCKET`.
    #[serde(default)]
    socket: Option<PathBuf>,
    /// DCL3c: the background work open when the Daemon last looked.
    #[serde(default)]
    background: Option<claude_code::background::Retained>,
    /// A12a: the Status last published for the Run, so a reopen starts from it.
    #[serde(default)]
    status: Option<Status>,
    /// UKR4: the Channel as last read, so a reopen keeps it.
    #[serde(default)]
    channel: Option<Channel>,
}

impl Agents {
    /// Save the owner behind client Terminal `terminal_id` for Agent `id`'s current Attempt.
    /// A Terminal the client owns directly has no record, and reopening reports its Agent `done`.
    pub(super) fn save_owner(&self, id: &str, terminal_id: &str) -> Result<(), RpcError> {
        let Some((core_id, adopted)) = self.shared.terminals.core_record(terminal_id)? else {
            return Ok(());
        };
        let Some(attempt) = self
            .shared
            .rail()
            .node(crate::rail::agent_id(id)?)?
            .attempt()
        else {
            return Ok(());
        };
        let (status, channel, background) = {
            let runs = self.shared.runs();
            let live = match runs.slot(id) {
                Some(Slot::Running(run)) if run.attempt() == attempt.as_str() => {
                    Some((run.view().status.clone(), run.view().retained.clone()))
                }
                _ => None,
            };
            let channel = runs
                .agent(id)
                .and_then(|agent| agent.facts.channel.clone())
                .filter(|(of, _)| of == attempt.as_str())
                .map(|(_, channel)| channel);
            let (status, background) = live.unwrap_or_default();
            (status, channel, background)
        };
        let file = self.shared.owner_file(id);
        let body = serde_json::to_vec(&Stored {
            attempt,
            core_id,
            cwd: adopted.cwd,
            cols: adopted.cols,
            rows: adopted.rows,
            program: adopted.program,
            // A resume continues its conversation, so the input it already received stays.
            input_started: self.input_started(id),
            inbox: Some(self.launcher.socket_path(id).map_err(RpcError::internal)?),
            socket: rpc::socket_path().ok(),
            background,
            status,
            channel,
        })
        .map_err(RpcError::internal)?;
        let dir = file
            .parent()
            .ok_or_else(|| RpcError::internal("owners file has no directory"))?;
        std::fs::create_dir_all(dir).map_err(RpcError::internal)?;
        std::fs::write(file, body).map_err(RpcError::internal)
    }

    /// Attach every saved owner whose Agent, Attempt and core terminal still match, and return
    /// the Agents it kept. A record whose terminal the core lost, or whose program ended, is
    /// dropped and its Agent stays `done` (A8). Call once after `Agents::open`.
    pub async fn reattach_owners(&self) -> Vec<String> {
        let mut kept = Vec::new();
        let forked = self.forked;
        let entries = std::fs::read_dir(self.dir.join("owners")).ok();
        for entry in entries.into_iter().flatten().flatten() {
            let path = entry.path();
            let Some(id) = path.file_stem().and_then(|s| s.to_str()).map(str::to_owned) else {
                continue;
            };
            // FOP5978b: a Fork joins no Terminal of the live App and drops the records.
            if forked {
                let _ = std::fs::remove_file(&path);
                continue;
            }
            let stored = std::fs::read(&path)
                .ok()
                .and_then(|body| serde_json::from_slice::<Stored>(&body).ok());
            let attached = match stored {
                Some(stored) => self.reattach(&id, stored).await,
                None => false,
            };
            if attached {
                kept.push(id);
            } else {
                let _ = std::fs::remove_file(&path);
            }
        }
        if !forked {
            self.reconcile_core().await;
            self.shared.rearm_first_prompt_bounds();
        }
        kept
    }

    /// MC52 at the Daemon's open: the core's live list for this Project is made to match its
    /// Agents. A core that cannot be reached leaves each Agent's start to read the list (MC53).
    async fn reconcile_core(&self) {
        let ids: Vec<String> = match self.shared.rail().tree() {
            Ok(nodes) => nodes.into_iter().map(|node| node.base.id).collect(),
            Err(_) => return,
        };
        let project = self.project_dir().to_string_lossy().into_owned();
        let _ = self
            .shared
            .terminals
            .reconcile_at_open(&project, &ids)
            .await;
    }

    /// The sockets the kept owners' programs inherited as `RUPD_SOCKET` (S1, S3): the reopened
    /// Daemon also answers there, so their hooks and MCP reach the reopened Project unchanged.
    pub fn retained_sockets(&self) -> Vec<PathBuf> {
        if self.forked {
            return Vec::new();
        }
        let Ok(entries) = std::fs::read_dir(self.dir.join("owners")) else {
            return Vec::new();
        };
        let mut sockets: Vec<PathBuf> = entries
            .flatten()
            .filter_map(|entry| std::fs::read(entry.path()).ok())
            .filter_map(|body| serde_json::from_slice::<Stored>(&body).ok())
            .filter_map(|stored| stored.socket)
            .collect();
        sockets.sort();
        sockets.dedup();
        sockets
    }

    async fn reattach(&self, id: &str, stored: Stored) -> bool {
        let (node, conversation) = {
            let rail = self.shared.rail();
            match (
                crate::rail::agent_id(id).and_then(|id| rail.node(id)),
                crate::rail::agent_id(id).and_then(|id| rail.conversation(id)),
            ) {
                (Ok(node), Ok(conversation)) => (node, conversation),
                _ => return false,
            }
        };
        if node.attempt().as_ref().map(Ordinal::as_str) != Some(stored.attempt.as_str()) {
            return false;
        }
        let adopted = terminal::Adopted {
            cwd: stored.cwd.clone(),
            cols: stored.cols,
            rows: stored.rows,
            program: stored.program.clone(),
            machine: node.machine(),
        };
        let Ok(spawned) = self
            .shared
            .terminals
            .reattach(&stored.core_id, adopted, None)
            .await
        else {
            return false;
        };
        let cwd = conversation.map_or_else(
            || self.project_dir().to_string_lossy().into_owned(),
            |(_, cwd)| cwd,
        );
        let Ok(adapter) = crate::models::adapter(node.engine().as_deref()) else {
            return false;
        };
        let clock = Arc::clone(&self.shared.clock);
        let mut fold = Fold::new(adapter.starting(move || clock()));
        fold.observe(Observation::Finished(
            crate::rail_view::finished_of(&self.shared.rail(), id).unwrap_or_default(),
        ));
        if let Some(kept) = stored.background {
            fold.observe(Observation::Resumed(kept));
        }
        let saved_status = stored
            .status
            .as_ref()
            .is_some_and(|s| !(s.kind == Kind::Working && s.label == "starting"));
        if let Some(status) = stored.status {
            fold.observe(Observation::Restored(status));
        }
        let run = Run::reattached(
            fold,
            stored.attempt.clone(),
            spawned.id.clone(),
            cwd,
            stored.input_started,
        );
        let placed = {
            let mut rail = self.shared.rail();
            let mut runs = self.shared.runs();
            if runs.agent(id).is_some() {
                false
            } else if crate::rail::agent_id(id)
                .and_then(|id| rail.attach_terminal(id, &spawned.id))
                .is_ok()
            {
                runs.put(id, Slot::Running(run));
                // UKR4: the Channel read before the exit stands, with no deadline re-armed.
                if let (Some(channel), Some(agent)) = (stored.channel, runs.agent_mut(id)) {
                    agent.facts.channel = Some((stored.attempt.to_string(), channel));
                }
                true
            } else {
                false
            }
        };
        if !placed {
            return false;
        }
        if let Some(inbox) = &stored.inbox {
            self.launcher.reattach_inbox(id, inbox);
        }
        if !saved_status {
            self.shared
                .settle_quiet_reattach(id, stored.attempt.as_str());
        }
        tokio::spawn(watch(
            Arc::clone(&self.shared),
            id.to_owned(),
            stored.attempt,
            spawned.events,
        ));
        true
    }
}

impl Shared {
    /// CR8718a: the stream of Agent `id`'s Terminal ended with no exit code. When the core's list
    /// still holds the Terminal live for this Attempt the program has not ended, so attach it again
    /// as `reattach_owners` does and answer the new Terminal's events; the row keeps its Status.
    /// `None` leaves the end to stand: a stop under way, a program the core no longer holds live,
    /// or a core that cannot be reached.
    pub(super) async fn reattach_after_end(
        &self,
        id: &str,
        attempt: &Ordinal,
    ) -> Option<tokio::sync::broadcast::Receiver<Arc<EventData>>> {
        {
            let runs = self.runs();
            let Some(Slot::Running(run)) = runs.slot(id) else {
                return None;
            };
            if run.ordinal() != attempt || run.ended() || run.end_foreseen() {
                return None;
            }
        }
        let stored: Stored =
            serde_json::from_slice(&std::fs::read(self.owner_file(id)).ok()?).ok()?;
        if stored.attempt != *attempt {
            return None;
        }
        let adopted = terminal::Adopted {
            cwd: stored.cwd,
            cols: stored.cols,
            rows: stored.rows,
            program: stored.program,
            machine: self
                .rail()
                .node(crate::rail::agent_id(id).ok()?)
                .ok()?
                .machine(),
        };
        let spawned = self
            .terminals
            .reattach(&stored.core_id, adopted, None)
            .await
            .ok()?;
        let placed = {
            let mut rail = self.rail();
            let mut runs = self.runs();
            match runs.slot_mut(id) {
                Some(Slot::Running(run)) if run.ordinal() == attempt && !run.end_foreseen() => {
                    run.set_terminal_id(spawned.id.clone());
                    crate::rail::agent_id(id)
                        .and_then(|id| rail.attach_terminal(id, &spawned.id))
                        .is_ok()
                }
                _ => false,
            }
        };
        placed.then_some(spawned.events)
    }

    /// A8473k, A8473l: a reattached run with no saved or a saved `starting` Status has no start ack to wait for, so after
    /// `channel_deadline` a Status still `starting` is `idle` and a `pending` Channel is `missing`.
    fn settle_quiet_reattach(self: &Arc<Self>, id: &str, attempt: &str) {
        let (shared, id, attempt) = (Arc::clone(self), id.to_owned(), attempt.to_owned());
        tokio::spawn(async move {
            tokio::time::sleep(shared.events.channel_deadline).await;
            shared.set_channel(Actor::daemon(), &id, &attempt, Channel::Missing);
            let mut runs = shared.runs();
            let Some(agent) = runs.agent_mut(&id) else {
                return;
            };
            let Slot::Running(run) = &mut agent.slot else {
                return;
            };
            let starting = run.attempt() == attempt
                && run
                    .view()
                    .status
                    .as_ref()
                    .is_some_and(|s| s.kind == Kind::Working && s.label == "starting");
            if !starting {
                return;
            }
            let idle = Status {
                kind: Kind::Idle,
                label: "idle".into(),
                since: (shared.clock)(),
                finished: run.view().finished.to_string(),
            };
            run.observe(Observation::Restored(idle.clone()));
            if let Err(error) =
                shared.publish_status(run, &mut agent.facts, &id, &Actor::daemon(), idle)
            {
                eprintln!("agents: could not announce {id}'s Status: {error}");
            }
        });
    }

    fn owner_file(&self, id: &str) -> PathBuf {
        self.rail_view
            .data_dir
            .join("owners")
            .join(format!("{id}.json"))
    }

    /// Keep admission beside the verified owner, fenced to its original Attempt.
    pub(super) fn save_input_started(&self, id: &str, attempt: &str) -> Result<(), RpcError> {
        self.update_owner(id, attempt, |stored| {
            !std::mem::replace(&mut stored.input_started, true)
        })
    }

    /// U6260b: whether the conversation `id` resumes already received the user's input, per its
    /// owner record, whichever Attempt wrote it. No record, or an unreadable one, says no.
    pub(super) fn owner_input_started(&self, id: &str) -> bool {
        std::fs::read(self.owner_file(id))
            .ok()
            .and_then(|body| serde_json::from_slice::<Stored>(&body).ok())
            .is_some_and(|stored| stored.input_started)
    }

    /// A12a: keep the Status last published beside the verified owner, fenced to its Attempt.
    pub(super) fn save_status(
        &self,
        id: &str,
        attempt: &str,
        status: &Status,
    ) -> Result<(), RpcError> {
        self.update_owner(id, attempt, |stored| {
            stored.status.as_ref() != Some(status) && {
                stored.status = Some(status.clone());
                true
            }
        })
    }

    /// UKR4: keep the Channel beside the verified owner, fenced to its Attempt.
    pub(super) fn save_channel(
        &self,
        id: &str,
        attempt: &str,
        channel: Channel,
    ) -> Result<(), RpcError> {
        self.update_owner(id, attempt, |stored| {
            stored.channel != Some(channel) && {
                stored.channel = Some(channel);
                true
            }
        })
    }

    /// DCL3c: keep the open background work beside the verified owner, fenced to its Attempt.
    pub(super) fn save_background(
        &self,
        id: &str,
        attempt: &str,
        background: Option<claude_code::background::Retained>,
    ) -> Result<(), RpcError> {
        self.update_owner(id, attempt, |stored| {
            stored.background != background && {
                stored.background = background;
                true
            }
        })
    }

    /// Rewrite the owner record of `id` when `change` reports a change; no record, or one of
    /// another Attempt, stays as it is.
    fn update_owner(
        &self,
        id: &str,
        attempt: &str,
        change: impl FnOnce(&mut Stored) -> bool,
    ) -> Result<(), RpcError> {
        let path = self.owner_file(id);
        let body = match std::fs::read(&path) {
            Ok(body) => body,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(RpcError::internal(error)),
        };
        let mut stored: Stored = serde_json::from_slice(&body).map_err(RpcError::internal)?;
        if stored.attempt != attempt || !change(&mut stored) {
            return Ok(());
        }
        let mut file = tempfile::NamedTempFile::new_in(
            path.parent()
                .ok_or_else(|| RpcError::internal("owners file has no directory"))?,
        )
        .map_err(RpcError::internal)?;
        serde_json::to_writer(&mut file, &stored).map_err(RpcError::internal)?;
        file.persist(&path).map_err(RpcError::internal)?;
        Ok(())
    }
}
