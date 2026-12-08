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
    slot: slots::Slot,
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
        let log = Arc::clone(&screen.locked("terminal screen lock")?.log);
        let (seen, reported, offset, mut log) = {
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
            // Taken before the screen lock is released, so a snapshot that sees the new `after` waits for the push below.
            let log = log.locked("terminal log lock")?;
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
            (seen, reported, offset, log)
        };
        {
            log.push(data);
            // Sent under the log's lock so a subscription's start and a catch-up's end never straddle a chunk.
            if output.receiver_count() > 0 {
                let _ = output.send(Chunk {
                    offset,
                    bytes: Arc::from(data),
                });
            }
        }
        drop(log);
        if shared.answer_status_query.load(Ordering::Relaxed) && !reported.reply.is_empty() {
            shared.type_into_at(number, slot, reported.reply);
        }
        for records in reported.changes {
            shared.changed(number, records);
        }
        shared.answer(number, slot, &seen.requests);
        seen.titles
            .into_iter()
            .try_for_each(|title| shared.retitle(number, slot, title))?;
    }
    Ok(())
}

impl Shared {
    /// X17: queue `bytes` for the program of Terminal `number`; a program that no longer reads is told on stderr.
    pub(super) fn type_into(&self, number: u64, bytes: Vec<u8>) {
        let slot = match self.table() {
            Ok(table) => table.slot(number),
            Err(err) => {
                log::warn!("terminal {number}: reply dropped: {err}");
                return;
            }
        };
        if let Some(slot) = slot {
            self.type_into_at(number, slot, bytes);
        }
    }

    pub(super) fn type_into_at(&self, number: u64, slot: slots::Slot, bytes: Vec<u8>) {
        let handle = match self.table() {
            Ok(table) => table.at(slot).and_then(|entry| entry.handle.clone()),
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
    pub(super) fn answer(&self, number: u64, slot: slots::Slot, requests: &[scheme::Request]) {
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
            self.type_into_at(number, slot, replies);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::tests::ALLOCATOR;
    use stats_alloc::Region;

    #[test]
    fn tl8932c_publish_releases_the_screen_lock_before_the_log_append() {
        let dir = tempfile::tempdir().unwrap();
        let terminals = Terminals::open(dir.path(), rpc::Bus::new()).unwrap();
        let screen = Arc::new(Mutex::new(ScreenState::new(80, 24)));
        let (output, mut listener) = broadcast::channel::<Chunk>(256);
        let seen = Arc::clone(&screen);
        let received = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counted = Arc::clone(&received);
        let listening = std::thread::spawn(move || {
            let mut free = Vec::with_capacity(256);
            while let Ok(chunk) = listener.blocking_recv() {
                free.push((chunk.bytes.len(), seen.try_lock().is_ok()));
                counted.fetch_add(1, Ordering::SeqCst);
            }
            free
        });
        let chunk: Vec<u8> = b"x\r".iter().copied().cycle().take(8192).collect();
        let mut published = 0;
        let mut publish = |data: &[u8]| {
            publish(
                &terminals.shared,
                1,
                slots::Slot::dangling(),
                data,
                &OnceLock::new(),
                &screen,
                &output,
            )
            .unwrap();
            published += 1;
            while received.load(Ordering::SeqCst) < published {
                std::thread::yield_now();
            }
        };
        for _ in 0..200 {
            publish(&chunk);
        }
        let region = Region::new(ALLOCATOR);
        publish(&chunk);
        let allocated = region.change().allocations;
        drop(output);
        let free = listening.join().unwrap();
        assert_eq!(free.len(), 201);
        assert!(free.iter().all(|(len, free)| *len == 8192 && *free));
        assert!(allocated <= 1, "a chunk allocated {allocated} times");
    }

    #[test]
    fn tl8932e_a_snapshot_cut_never_lies_beyond_the_log() {
        let dir = tempfile::tempdir().unwrap();
        let terminals = Terminals::open(dir.path(), rpc::Bus::new()).unwrap();
        let screen = Arc::new(Mutex::new(ScreenState::new(80, 24)));
        let (output, _listener) = broadcast::channel::<Chunk>(256);
        let publishing = {
            let (shared, screen) = (Arc::clone(&terminals.shared), Arc::clone(&screen));
            std::thread::spawn(move || {
                for _ in 0..2000 {
                    publish(
                        &shared,
                        1,
                        slots::Slot::dangling(),
                        b"hello\r\n",
                        &OnceLock::new(),
                        &screen,
                        &output,
                    )
                    .unwrap();
                }
            })
        };
        while !publishing.is_finished() {
            let state = screen.lock().unwrap();
            let after = Terminals::settled_after(&state).unwrap();
            assert_eq!(after, state.after);
            state.log.lock().unwrap().raw(after).unwrap();
        }
        publishing.join().unwrap();
    }
}
