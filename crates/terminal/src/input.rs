//! Ordered Terminal input and physical completion.
use super::*;

impl Terminals {
    /// A4899a: exercise physical prompt formatting without a program or PTY.
    #[cfg(feature = "test-support")]
    pub fn with_test_input(mut self, writer: impl Write + Send + 'static) -> Self {
        self.test_input = Some(Mutex::new(Box::new(writer)));
        self
    }

    /// Queue `bytes` to be typed into a running Terminal and return without waiting for the program to
    /// read them. `NOT_FOUND` if it is unknown or has exited; `CONFLICT` if the program has left
    /// [`WRITE_BACKLOG`] writes unread.
    pub async fn write(&self, id: &str, bytes: &[u8]) -> Result<(), RpcError> {
        Ok(self.write_at(id, bytes, (self.shared.clock)())?)
    }

    pub(super) fn write_at(&self, id: &str, bytes: &[u8], received: f64) -> Result<(), Error> {
        let number = parse_terminal_number(id)?;
        let slot = self.shared.table()?.slot(number);
        let slot = slot.ok_or_else(|| Error::not_found(format!("running terminal {id}")))?;
        self.write_to(slot, id, bytes, received)
    }

    /// One key or paste for the Terminal `slot` names: the lookup by id happened once, before.
    pub(super) fn write_to(
        &self,
        slot: slots::Slot,
        id: &str,
        bytes: &[u8],
        received: f64,
    ) -> Result<(), Error> {
        let handle = {
            let table = self.shared.table()?;
            let entry = table
                .at(slot)
                .ok_or_else(|| Error::not_found(format!("running terminal {id}")))?;
            if entry.read_only {
                return Err(Error::conflict(format!("terminal {id} is read-only")));
            }
            entry
                .handle
                .clone()
                .ok_or_else(|| Error::not_found(format!("running terminal {id}")))?
        };
        let samples = match handle.recorder.get() {
            Some(recorder) => recorder.locked("recorder lock")?.receive(bytes, received)?,
            None => Vec::new(),
        };
        handle.enqueue(id, Input::Bytes(Keys::from_slice(bytes), samples))
    }

    /// Await the physical write and flush in input order. Refusal to enqueue has no effect;
    /// IO failure or a lost input-thread result is UNKNOWN_OUTCOME and must not be retried.
    /// Success leaves no bytes from this call queued (it does not await the child's read).
    pub async fn write_completed(&self, id: &str, bytes: Vec<u8>) -> Result<(), RpcError> {
        self.write_with(id, move |writer| {
            writer
                .write_all(&bytes)
                .and_then(|()| writer.flush())
                .map_err(|err| {
                    Error::unknown_outcome(format!(
                        "Terminal write may be partial: {err}; do not retry"
                    ))
                    .into()
                })
        })
        .await
    }

    /// Run an effect on the input thread at its place in the Terminal's write order, and
    /// return its result after it finishes. The effect may refuse before writing; a queued
    /// effect whose caller disappeared is skipped. B6 uses this to hold the prompt check
    /// through the physical write, rather than checking before the input queue.
    pub async fn write_with(
        &self,
        id: &str,
        effect: impl FnOnce(&mut dyn Write) -> Result<(), RpcError> + Send + 'static,
    ) -> Result<(), RpcError> {
        self.refuse_read_only(id)?;
        #[cfg(feature = "test-support")]
        if let Some(writer) = &self.test_input {
            return effect(&mut **writer.locked("test input lock")?);
        }
        let (tx, rx) = tokio::sync::oneshot::channel();
        let effect = move |writer: &mut dyn Write| effect(writer).map_err(Error::from);
        self.enqueue(id, Input::Effect(Box::new(effect), tx))?;
        let result = rx.await.map_err(|_| {
            Error::unknown_outcome(
                "Terminal input ended before reporting its physical effect; do not retry",
            )
        })?;
        Ok(result?)
    }

    fn enqueue(&self, id: &str, input: Input) -> Result<(), Error> {
        self.running(id)?.enqueue(id, input)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use stats_alloc::{INSTRUMENTED_SYSTEM, Region, StatsAlloc};
    use std::alloc::System;

    #[global_allocator]
    pub(crate) static ALLOCATOR: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;

    struct Sink(Arc<Mutex<Vec<u8>>>);

    impl Write for Sink {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[tokio::test]
    async fn tl8932d_a_key_allocates_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let terminals = Terminals::open(dir.path(), rpc::Bus::new()).unwrap();
        let id = terminals.open_read_only("8932", 80, 24).unwrap();
        let conn = Arc::new(
            crate::host::tests::fake_core(Vec::new(), serde_json::json!({"exit_code": 0})).await,
        );
        let stream = conn.attach("t", 80, 24, 0).await.unwrap();
        let (input, mut queued) = tokio::sync::mpsc::channel(WRITE_BACKLOG);
        let (_ended, program_ended) = watch::channel(false);
        let number: u64 = id.parse().unwrap();
        {
            let mut table = terminals.shared.table().unwrap();
            let entry = table.get_mut(&number).unwrap();
            entry.read_only = false;
            entry.handle = Some(Arc::new(Handle {
                link: Arc::new(Mutex::new(Link {
                    conn: Arc::clone(&conn),
                    tx: stream.sender(),
                })),
                core_id: "t".to_owned(),
                machine: None,
                input,
                ended: program_ended,
                recorder: Arc::new(OnceLock::new()),
            }));
        }
        let keys: Vec<u8> = (0..1100).map(|n| b"abcdefgh \x7f\r"[n % 11]).collect();
        let written = Arc::new(Mutex::new(Vec::with_capacity(keys.len())));
        let mut sink = Sink(Arc::clone(&written));
        let clock = || 0.0;
        let mut type_key = |key: &[u8]| {
            terminals.write_at(&id, key, 0.0).unwrap();
            let Ok(next) = queued.try_recv() else {
                panic!("no input queued")
            };
            assert!(crate::stream::type_one(number, next, &mut sink, &clock));
        };
        // The channel's first blocks are the fixture's: they fill before the counted keys.
        keys[..100].chunks(1).for_each(&mut type_key);
        let region = Region::new(ALLOCATOR);
        keys[100..].chunks(1).for_each(&mut type_key);
        let allocated = region.change().allocations;
        assert_eq!(allocated, 0, "1000 keys allocated {allocated} times");
        assert_eq!(*written.lock().unwrap(), keys);
    }
}
