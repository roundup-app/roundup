use super::*;
use crate::reconcile::{Listed, Step, apply, reconcile};

/// What a reattached Terminal's record needs that the core does not hold.
pub struct Adopted {
    pub cwd: String,
    pub cols: u16,
    pub rows: u16,
    pub program: String,
    /// The Machine the Terminal runs on; `None` is this Mac.
    pub machine: Option<String>,
}

impl Terminals {
    /// Forget `owner`'s oldest exited Terminal when it holds [`OWNED_CAP`]; true when one went.
    pub(super) fn evict_for_cap(&self, owner: &str) -> Result<bool, Error> {
        let mut table = self.shared.table()?;
        let parked: Vec<(u64, bool)> = table
            .iter()
            .filter(|(_, entry)| entry.info.owner.as_deref() == Some(owner))
            .map(|(number, entry)| (*number, entry.handle.is_none()))
            .collect();
        if parked.len() < OWNED_CAP {
            return Ok(false);
        }
        let oldest_exited = parked
            .iter()
            .find(|(_, exited)| *exited)
            .map(|(number, _)| *number);
        match oldest_exited {
            Some(number) => {
                table.remove(&number);
                self.shared.changed(number, Vec::new());
                Ok(true)
            }
            None => Err(Error::conflict(format!(
                "{owner} already runs {OWNED_CAP} terminals"
            ))),
        }
    }

    /// MC12: every Terminal starts through the core: `terminal.run`, then an attach whose stream
    /// feeds the output, screen and status records on a thread of its own.
    pub(super) async fn start(
        &self,
        params: SpawnParams,
        owner: Option<String>,
        labels: Option<Value>,
    ) -> Result<Spawned, Error> {
        // U7191e: a closed core connection is reopened and the start tried once more; the retry
        // attaches a program the first try already started (MC52), never a second one.
        reopen_once(
            || self.start_once(params.clone(), owner.clone(), labels.clone()),
            || async { self.core.lock().await.take() },
        )
        .await
    }

    async fn start_once(
        &self,
        params: SpawnParams,
        owner: Option<String>,
        labels: Option<Value>,
    ) -> Result<Spawned, Error> {
        check_program(&params)?;
        window(params.cols, params.rows)?;
        let (conn, host) = match &params.machine {
            // The core of a Machine checks the cwd itself and answers `spawn_failed`.
            Some(machine) => {
                remote::check_machine(machine)?;
                let (conn, host) = self.remote_with_host(machine).await?;
                (conn, Some(host))
            }
            None => {
                if !Path::new(&params.cwd).is_dir() {
                    return Err(invalid(format!("cwd is not a directory: {}", params.cwd)));
                }
                (self.core().await?, None)
            }
        };
        let number = self.next.fetch_add(1, Ordering::Relaxed);
        // MC52: the core's list is read first; an Agent's one live program is attached, never
        // started a second time.
        if let Some(Listed { address, .. }) = self.labelled_program(&conn, labels.as_ref()).await {
            let pid = conn
                .call("terminal.get", serde_json::json!({"terminal": address}))
                .await
                .ok()
                .and_then(|got| got.get("pid").and_then(Value::as_u64))
                .and_then(|pid| u32::try_from(pid).ok());
            let adopted = Adopted {
                cwd: params.cwd,
                cols: params.cols,
                rows: params.rows,
                program: program_name(params.command.as_deref()),
                machine: params.machine,
            };
            return self
                .adopt(conn, host, address, pid, adopted, owner, number)
                .await;
        }
        let ran = host::run(&conn, &self.shared, &params, number, labels.as_ref()).await?;
        let core_id = ran
            .get("address")
            .and_then(Value::as_str)
            .ok_or_else(|| Error::internal("terminal.run answered no address"))?
            .to_owned();
        let pid = ran
            .get("pid")
            .and_then(Value::as_u64)
            .and_then(|pid| u32::try_from(pid).ok());
        self.adopt(
            conn,
            host,
            core_id,
            pid,
            Adopted {
                cwd: params.cwd,
                cols: params.cols,
                rows: params.rows,
                program: program_name(params.command.as_deref()),
                machine: params.machine,
            },
            owner,
            number,
        )
        .await
    }

    /// LP8753a: the live program the core holds for Agent `agent` of `project` on `machine`
    /// (`None` is this Mac), after ending its idle extras (MC52); `None` for no program, or a core
    /// or list that cannot be reached.
    pub async fn live_program(
        &self,
        machine: Option<&str>,
        project: &str,
        agent: &str,
    ) -> Option<Listed> {
        let conn = match machine {
            Some(machine) => self.remote(machine).await.ok()?,
            None => self.core().await.ok()?,
        };
        crate::reconcile::for_agent(&conn, project, agent)
            .await
            .ok()
            .flatten()
    }

    /// The live program the core already holds for the Agent `labels` name, after ending its idle
    /// extras; `None` for no labels, no program, or a list that cannot be read (the start goes on).
    async fn labelled_program(&self, conn: &herdr::Conn, labels: Option<&Value>) -> Option<Listed> {
        let label = |key: &str| labels?.get(key)?.as_str();
        let (project, agent) = (
            label(crate::reconcile::PROJECT)?,
            label(crate::reconcile::AGENT)?,
        );
        crate::reconcile::for_agent(conn, project, agent)
            .await
            .ok()
            .flatten()
    }

    /// MC52 when the Daemon opens: read the core's live list for `project`, end the idle extras and
    /// the Terminals of an Agent not in `agents`, and keep each finished Terminal (adopt it, so its
    /// screen and exit code stay in the table) before `terminal.rm` removes it. Starting stays with
    /// each Agent's start. Answers the steps it carried out and the one live program it left for
    /// each Agent to attach (LP8753b). A Terminal without the Project label is no step (MC54).
    pub async fn reconcile_open(
        &self,
        project: &str,
        agents: &[String],
    ) -> Result<(Vec<Step>, Vec<Listed>), Error> {
        let conn = self.core().await?;
        let (listed, steps) = reconcile(&conn, project, agents)
            .await
            .map_err(|err| Error::core(&err))?;
        let (mut done, mut live) = (Vec::new(), Vec::new());
        for step in steps {
            match &step {
                Step::End(_) => {}
                Step::Remove(address) => self.keep_finished(&conn, address).await?,
                Step::Attach(address) => {
                    live.extend(listed.iter().find(|t| &t.address == address).cloned());
                    continue;
                }
                Step::Start(_) => continue,
            }
            apply(&conn, &step).await.map_err(|err| Error::core(&err))?;
            done.push(step);
        }
        Ok((done, live))
    }

    /// `reconcile_open` for the Daemon's own open. A test-support core is one per process (its
    /// session carries the pid), so a Daemon that has not started one has no list to reconcile and
    /// starts none: its scratch home would outlive a Daemon that is killed.
    pub async fn reconcile_at_open(
        &self,
        project: &str,
        agents: &[String],
    ) -> Result<(Vec<Step>, Vec<Listed>), Error> {
        #[cfg(feature = "test-support")]
        if self.core.lock().await.is_none() {
            return Ok(Default::default());
        }
        self.reconcile_open(project, agents).await
    }

    /// Adopt the finished Terminal `address` and wait for its replayed screen and exit code to land
    /// in the table, so removing it from the core loses neither.
    async fn keep_finished(&self, conn: &Arc<herdr::Conn>, address: &str) -> Result<(), Error> {
        let got = conn
            .call("terminal.get", serde_json::json!({"terminal": address}))
            .await
            .map_err(|err| Error::core(&err))?;
        let text = |key: &str| got.get(key).and_then(Value::as_str).map(str::to_owned);
        let number = self.next.fetch_add(1, Ordering::Relaxed);
        let mut spawned = self
            .adopt(
                Arc::clone(conn),
                None,
                address.to_owned(),
                None,
                Adopted {
                    cwd: text("cwd").unwrap_or_default(),
                    cols: 80,
                    rows: 24,
                    program: text("program").unwrap_or_else(|| "terminal".to_owned()),
                    machine: None,
                },
                None,
                number,
            )
            .await?;
        // The exit event is published after the replayed screen and the code are in the table.
        let exited = async {
            while let Ok(event) = spawned.events.recv().await {
                if matches!(event.as_ref(), EventData::TerminalExited(_)) {
                    break;
                }
            }
        };
        let _ = tokio::time::timeout(Duration::from_secs(5), exited).await;
        Ok(())
    }

    /// A12a: the core's id for Terminal `id` and what a reattach needs, or `None` for a Terminal
    /// that has ended.
    pub fn core_record(&self, id: &str) -> Result<Option<(String, Adopted)>, Error> {
        let Ok(number) = id.parse::<u64>() else {
            return Ok(None);
        };
        let table = self.shared.table()?;
        let Some(entry) = table.get(&number) else {
            return Ok(None);
        };
        let Some(handle) = &entry.handle else {
            return Ok(None);
        };
        let screen = entry.screen.locked("screen")?;
        Ok(Some((
            handle.core_id.clone(),
            Adopted {
                cwd: entry.info.cwd.clone(),
                cols: screen.cols,
                rows: screen.rows,
                program: entry.info.program.clone(),
                machine: handle.machine.clone(),
            },
        )))
    }

    /// Reattach Terminal `core_id`, which the core kept across the Daemon: attach it again, with
    /// no launch and no input. A terminal the core no longer holds, or whose program has ended,
    /// is the caller's error, and its Agent stays `done` (A8).
    pub async fn reattach(
        &self,
        core_id: &str,
        adopted: Adopted,
        owner: Option<String>,
    ) -> Result<Spawned, Error> {
        window(adopted.cols, adopted.rows)?;
        let (conn, host) = match &adopted.machine {
            Some(machine) => {
                remote::check_machine(machine)?;
                let (conn, host) = self.remote_with_host(machine).await?;
                (conn, Some(host))
            }
            None => (self.core().await?, None),
        };
        let got = conn
            .call("terminal.get", serde_json::json!({"terminal": core_id}))
            .await
            .map_err(|err| Error::not_found(format!("terminal {core_id} ({})", err.code())))?;
        if got.get("state").and_then(Value::as_str) != Some("live") {
            return Err(Error::not_found(format!("terminal {core_id} is not live")));
        }
        let pid = got
            .get("pid")
            .and_then(Value::as_u64)
            .and_then(|pid| u32::try_from(pid).ok());
        let number = self.next.fetch_add(1, Ordering::Relaxed);
        self.adopt(conn, host, core_id.to_owned(), pid, adopted, owner, number)
            .await
    }

    /// Attach `core_id` and publish its stream as Terminal `number`.
    #[allow(clippy::too_many_arguments)]
    async fn adopt(
        &self,
        conn: Arc<herdr::Conn>,
        host: Option<String>,
        core_id: String,
        pid: Option<u32>,
        adopted: Adopted,
        owner: Option<String>,
        number: u64,
    ) -> Result<Spawned, Error> {
        let mut nonce = [0u8; 32];
        getrandom::fill(&mut nonce).map_err(Error::internal)?;
        let incarnation = nonce.iter().map(|byte| format!("{byte:02x}")).collect();
        let params = adopted;
        let stream = conn
            .attach(
                &core_id,
                params.cols,
                params.rows,
                SNAPSHOT_SCROLLBACK as u32,
            )
            .await
            .map_err(|err| Error::core(&err))?;
        let link = Arc::new(Mutex::new(Link {
            conn: Arc::clone(&conn),
            tx: stream.sender(),
        }));
        let writer: Box<dyn Write + Send> = Box::new(host::StreamWriter(Arc::clone(&link)));
        let writer = match &self.input_writer {
            Some(adapt) => adapt(writer),
            None => writer,
        };
        let screen = Arc::new(Mutex::new(ScreenState::new(params.cols, params.rows)));
        let (ended, program_ended) = watch::channel(false);
        let (output, output_receiver) = broadcast::channel(OUTPUT_BACKLOG);
        let (input, queued) = mpsc::sync_channel(WRITE_BACKLOG);
        let recorder = Arc::new(OnceLock::new());
        let machine = params.machine;
        let handle = Arc::new(Handle {
            link: Arc::clone(&link),
            core_id: core_id.clone(),
            machine: machine.clone(),
            input,
            ended: program_ended.clone(),
            recorder,
        });
        let (sender, events) = broadcast::channel(EVENT_BACKLOG);
        self.shared
            .program_ends
            .locked("terminal program ends lock")?
            .insert(number, program_ended);
        self.shared.table()?.insert(
            number,
            Entry {
                pid,
                info: TerminalInfo {
                    program_pid: pid,
                    id: number.to_string(),
                    incarnation,
                    cwd: params.cwd,
                    title: None,
                    program: params.program,
                    running: true,
                    exit_code: None,
                    owner,
                    status: None,
                },
                events: sender,
                output: Some(output.clone()),
                handle: Some(Arc::clone(&handle)),
                read_only: false,
                screen: Arc::clone(&screen),
            },
        );
        let input_clock = Arc::clone(&self.shared.clock);
        std::thread::Builder::new()
            .name(format!("terminal-{number}-input"))
            .spawn(move || {
                crate::prefer_current_thread();
                stream::type_queued(number, queued, writer, input_clock)
            })
            .map_err(Error::internal)?;
        let shared = Arc::clone(&self.shared);
        let exit_hold = self.exit_hold.clone();
        let runtime = tokio::runtime::Handle::current();
        // MC14: a Machine's Terminal finds its channel again when the ssh to it is lost.
        let relink = machine.zip(host).map(|(machine, host)| {
            remote::relink(
                Arc::clone(&self.remotes),
                machine,
                host,
                core_id.clone(),
                Arc::clone(&link),
                Arc::clone(&screen),
                runtime.clone(),
            )
        });
        std::thread::Builder::new()
            .name(format!("terminal-{number}"))
            .spawn(move || {
                crate::prefer_current_thread();
                let closed = host::feed(
                    &shared,
                    number,
                    stream,
                    relink,
                    runtime.clone(),
                    &screen,
                    &output,
                );
                let code = match closed {
                    Ok(Some(code)) => Some(code),
                    Ok(None) => {
                        let conn = link.lock().map_or(conn, |link| Arc::clone(&link.conn));
                        runtime.block_on(host::finished_code(
                            &conn,
                            &core_id,
                            Duration::from_millis(100),
                        ))
                    }
                    Err(err) => {
                        log::warn!("terminal {number}: output stopped: {err}");
                        Some(i32::MAX)
                    }
                };
                ended.send_replace(true);
                if let Ok(mut ends) = shared.program_ends.locked("terminal program ends lock") {
                    ends.remove(&number);
                }
                if let Some(hold) = exit_hold {
                    hold();
                }
                drop(output);
                stopped(number, "exit not published", shared.finish(number, code));
            })
            .map_err(Error::internal)?;
        Ok(Spawned {
            id: number.to_string(),
            events,
            output: OutputStream {
                receiver: output_receiver,
                next: 0,
                after_gap: None,
            },
        })
    }
}

/// What the OS would refuse at exec time, caught here so it is the caller's error with a short message.
pub(super) fn check_program(params: &SpawnParams) -> Result<(), Error> {
    let argv = params.command.as_deref().unwrap_or_default();
    if params.command.is_some() && argv.first().is_none_or(String::is_empty) {
        return Err(invalid("command must start with a program name"));
    }
    let env = params.env.iter().flat_map(|(name, value)| [name, value]);
    if argv.iter().chain(env).any(|text| text.contains('\0')) {
        return Err(invalid("command and env must not contain NUL"));
    }
    if params
        .env
        .keys()
        .any(|name| name.is_empty() || name.contains('='))
    {
        return Err(invalid("env names must be non-empty and contain no '='"));
    }
    Ok(())
}

/// The basename of the program's argv0, else of `$SHELL`, else `terminal`.
fn program_name(command: Option<&[String]>) -> String {
    let shell = std::env::var("SHELL").ok();
    basename(
        command
            .and_then(<[String]>::first)
            .or(shell.as_ref())
            .map(String::as_str),
    )
}

/// The basename of `path`, else `terminal`.
pub(crate) fn basename(path: Option<&str>) -> String {
    path.and_then(|path| Path::new(path).file_name())
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty())
        .unwrap_or("terminal")
        .to_string()
}

/// U6144b: variables other terminals set that a program reads as that terminal's features.
pub(super) const OTHER_TERMINALS: &[&str] = &[
    // Owner decisions 2026-11-06 and 2026-11-28: the Terminal draws no pictures (U5984a).
    "CLAUDE_CODE_FORCE_TERMINAL_IMAGES",
    "TERM_PROGRAM",
    "TERM_PROGRAM_VERSION",
    "TERM_SESSION_ID",
    "TERMINFO",
    "TERMINAL_EMULATOR",
    "GHOSTTY_RESOURCES_DIR",
    "GHOSTTY_BIN_DIR",
    "GHOSTTY_SHELL_FEATURES",
    "KITTY_WINDOW_ID",
    "KITTY_PID",
    "KITTY_INSTALLATION_DIR",
    "KITTY_PUBLIC_KEY",
    "WEZTERM_EXECUTABLE",
    "WEZTERM_PANE",
    "WEZTERM_UNIX_SOCKET",
    "ITERM_SESSION_ID",
    "ITERM_PROFILE",
    "LC_TERMINAL",
    "LC_TERMINAL_VERSION",
    "VTE_VERSION",
    "KONSOLE_VERSION",
    "KONSOLE_DBUS_SESSION",
    "KONSOLE_DBUS_SERVICE",
    "WT_SESSION",
    "WT_PROFILE_ID",
    "ALACRITTY_LOG",
    "ALACRITTY_SOCKET",
    "ALACRITTY_WINDOW_ID",
    "WARP_IS_LOCAL_SHELL_SESSION",
    "TMUX",
    "TMUX_PANE",
    "STY",
];

/// U7191e: whether `error` is a core connection that closed, went silent or is missing.
fn is_core_loss(error: &Error) -> bool {
    matches!(error, Error::Internal(text)
        if ["core_closed", "core_silent", "core_missing"].iter().any(|code| text.starts_with(code)))
}

/// U7191e: run `op`; after a core-loss failure `reopen` the connection and run it once more. A
/// second failure is returned as it is.
async fn reopen_once<T, Op, Fut, Re, ReFut, Dropped>(mut op: Op, reopen: Re) -> Result<T, Error>
where
    Op: FnMut() -> Fut,
    Fut: std::future::Future<Output = Result<T, Error>>,
    Re: FnOnce() -> ReFut,
    ReFut: std::future::Future<Output = Dropped>,
{
    match op().await {
        Err(error) if is_core_loss(&error) => {
            reopen().await;
            op().await
        }
        other => other,
    }
}

#[cfg(test)]
mod reopen_tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[tokio::test]
    async fn u7191e_a_closed_core_connection_is_reopened_and_the_start_retried_once() {
        let (runs, reopened) = (AtomicUsize::new(0), AtomicUsize::new(0));
        let out = reopen_once(
            || async {
                if runs.fetch_add(1, Ordering::SeqCst) == 0 {
                    Err(Error::internal("core_closed: the core closed"))
                } else {
                    Ok(7)
                }
            },
            || async { reopened.fetch_add(1, Ordering::SeqCst) },
        )
        .await;
        assert_eq!(out.unwrap(), 7);
        assert_eq!(
            (runs.load(Ordering::SeqCst), reopened.load(Ordering::SeqCst)),
            (2, 1)
        );
    }

    #[tokio::test]
    async fn u7191e_a_second_core_failure_is_not_retried_again() {
        let runs = AtomicUsize::new(0);
        let out: Result<(), Error> = reopen_once(
            || async {
                runs.fetch_add(1, Ordering::SeqCst);
                Err(Error::internal("core_silent: no answer"))
            },
            || async {},
        )
        .await;
        assert!(out.is_err());
        assert_eq!(runs.load(Ordering::SeqCst), 2);
    }
}
