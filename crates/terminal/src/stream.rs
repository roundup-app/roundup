use super::*;

/// The error a writer returns to end the input thread without reporting the running effect's
/// result, so its caller sees a lost result (UNKNOWN_OUTCOME).
#[derive(Debug)]
pub struct InputEnded;

impl std::fmt::Display for InputEnded {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("input ended")
    }
}

impl std::error::Error for InputEnded {}

/// Remembers whether the writer returned `InputEnded`.
struct EndWatch<'a> {
    inner: &'a mut dyn Write,
    ended: bool,
}

impl EndWatch<'_> {
    fn watch<T>(&mut self, result: std::io::Result<T>) -> std::io::Result<T> {
        if let Err(err) = &result {
            self.ended |= err.get_ref().is_some_and(|inner| inner.is::<InputEnded>());
        }
        result
    }
}

impl Write for EndWatch<'_> {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let result = self.inner.write(bytes);
        self.watch(result)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        let result = self.inner.flush();
        self.watch(result)
    }
}

/// Feed queued writes to the core as one task of the runtime. Each input runs on the blocking pool:
/// an effect may wait on the program, and must never hold a runtime worker.
pub(super) async fn type_queued(
    number: u64,
    mut queued: tokio::sync::mpsc::Receiver<Input>,
    writer: Box<dyn Write + Send>,
    clock: Arc<dyn Fn() -> f64 + Send + Sync>,
) {
    let mut writer = Some(writer);
    while let Some(input) = queued.recv().await {
        let Some(mut sink) = writer.take() else {
            return;
        };
        let clock = Arc::clone(&clock);
        let Ok((sink, go_on)) = tokio::task::spawn_blocking(move || {
            let go_on = type_one(number, input, &mut *sink, &*clock);
            (sink, go_on)
        })
        .await
        else {
            return;
        };
        if !go_on {
            return;
        }
        writer = Some(sink);
    }
}

/// Type one queued input; false once the writer can take no more.
pub(super) fn type_one(
    number: u64,
    input: Input,
    writer: &mut (dyn Write + Send),
    clock: &(dyn Fn() -> f64 + Send + Sync),
) -> bool {
    match input {
        Input::Bytes(bytes, samples) => {
            if let Err(err) = writer.write_all(&bytes).and_then(|()| writer.flush()) {
                log::warn!("terminal {number}: input stopped: {err}");
                return false;
            }
            let written = if samples.is_empty() {
                None
            } else {
                Some(clock())
            };
            for sample in samples {
                match sample.locked("sample lock") {
                    Ok(mut sample) => sample.written = written,
                    Err(err) => {
                        log::warn!("terminal {number}: input stopped: {err}");
                        return false;
                    }
                }
            }
        }
        Input::Effect(effect, completed) => {
            if !completed.is_closed() {
                let mut watch = EndWatch {
                    inner: writer,
                    ended: false,
                };
                let result = effect(&mut watch);
                if watch.ended {
                    return false;
                }
                let _ = completed.send(result);
            }
        }
    }
    true
}

/// Publish one chunk of output to the recorder, screen, log, status records and listeners.
pub(super) fn publish(
    shared: &Shared,
    number: u64,
    data: &[u8],
    recorder: &OnceLock<Mutex<recorder::Recording>>,
    screen: &Mutex<ScreenState>,
    output: &broadcast::Sender<Chunk>,
) -> Result<(), Error> {
    let read = data.len();
    {
        if let Some(recorder) = recorder.get() {
            let at = (shared.clock)();
            recorder.locked("recorder lock")?.read(data, at)?;
        }
        let (seen, reported) = {
            let mut state = screen.locked("terminal screen lock")?;
            let offset = state.after;
            let parsed = state.ensure_parser().map(|parser| {
                catch_unwind(AssertUnwindSafe(|| {
                    parser.process(data);
                    std::mem::take(parser.callbacks_mut())
                }))
            });
            let reported = state.status.feed(data, (shared.clock)());
            state.after += read as u64;
            state.log.push(data);
            // Sent under the lock so a snapshot's `after` and a subscription's start never straddle a chunk.
            let _ = output.send(Chunk {
                offset,
                bytes: Arc::from(data),
            });
            let seen = match parsed {
                Some(Ok(seen)) => {
                    for request in &seen.requests {
                        if let scheme::Request::Notices(on) = request {
                            state.scheme_notices = *on;
                        }
                    }
                    seen
                }
                Some(Err(_)) => {
                    log::error!("terminal {number}: screen parser panicked; snapshots are off");
                    state.parser = ScreenParser::Failed;
                    Seen::default()
                }
                None => Seen::default(),
            };
            (seen, reported)
        };
        if shared.answer_status_query.load(Ordering::Relaxed) && !reported.reply.is_empty() {
            shared.type_into(number, reported.reply);
        }
        for records in reported.changes {
            shared.changed(number, records);
        }
        shared.answer(number, &seen.requests);
        seen.titles
            .into_iter()
            .try_for_each(|title| shared.retitle(number, title))?;
    }
    Ok(())
}

impl Shared {
    /// X17: queue `bytes` for the program of Terminal `number`; a program that no longer reads is told on stderr.
    pub(super) fn type_into(&self, number: u64, bytes: Vec<u8>) {
        let handle = match self.table() {
            Ok(table) => table.get(&number).and_then(|entry| entry.handle.clone()),
            Err(err) => {
                log::warn!("terminal {number}: reply dropped: {err}");
                return;
            }
        };
        if let Some(handle) = handle
            && let Err(err) = handle
                .input
                .try_send(Input::Bytes(Keys::from_slice(&bytes), Vec::new()))
        {
            log::warn!("terminal {number}: scheme reply dropped: {err}");
        }
    }

    /// X17: one reply per query, in the order asked; all but XTVERSION wait for the scheme the App last set.
    pub(super) fn answer(&self, number: u64, requests: &[scheme::Request]) {
        let palette = match self.scheme.locked("terminal scheme lock") {
            Ok(palette) => *palette,
            Err(err) => {
                log::warn!("terminal {number}: replies dropped: {err}");
                return;
            }
        };
        let replies: Vec<u8> = requests
            .iter()
            .filter_map(|request| match request {
                scheme::Request::Ask(scheme::Query::Version) => Some(scheme::version()),
                scheme::Request::Ask(query) => palette.map(|palette| palette.answer(*query)),
                scheme::Request::Notices(_) => None,
            })
            .flatten()
            .collect();
        if !replies.is_empty() {
            self.type_into(number, replies);
        }
    }
}
