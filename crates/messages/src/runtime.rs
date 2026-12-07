//! Message store ownership, initialization, clock and failure isolation.

use super::*;
use provenance::now_ms;

impl Env {
    /// The system clock, logging the Daemon-made Messages' Touches to `touches`.
    pub fn system(touches: Arc<provenance::Touches>) -> Self {
        Self {
            touches,
            clock: Arc::new(|| now_ms().max(0)),
            fault: Arc::new(|_| Ok(())),
        }
    }
}

pub(super) struct Inner {
    pub(super) store: Mutex<Store>,
    /// Answers `rail.tree`, the only thing `message.send` needs to know about a receiver: whether
    /// it names an Agent (or a Door) at all, and that Agent's Kind.
    pub(super) agents: Arc<dyn Module>,
    pub(super) bus: Bus,
    /// Starts the listener at most once: immediately when `open` already runs on a Tokio
    /// runtime, lazily on the first call otherwise (a caller that builds a `Messages` before
    /// its own runtime exists).
    pub(super) listener_started: std::sync::Once,
    /// Subscribed at `open`, before any runtime may exist, so no `agent.status` fires between
    /// `open` and the listener's first poll; `start_listener` takes it out at most once.
    pub(super) events: Mutex<Option<tokio::sync::broadcast::Receiver<contracts::Event>>>,
    /// A `Ctx` for the calls the listener makes on its own behalf (B9's resync), and where the
    /// Touches of the Messages the Daemon makes (B17) are logged.
    pub(super) touches: Arc<provenance::Touches>,
    pub(super) clock: Clock,
    pub(super) fault: Fault,
    // Test observers acknowledge whole background passes, including caught failures.
    #[cfg(test)]
    pub(super) completed: tokio::sync::broadcast::Sender<&'static str>,
    /// B22: the pushes of each Door's window.
    pub(super) pushes: tokio::sync::Mutex<pushes::Ledger>,
    /// DTC3: one comparison of `Seen` with the Rail at a time (`Messages::push_changes`).
    pub(super) comparing: tokio::sync::Mutex<()>,
    /// The push clock sleeps on this while no Message is `pending` and no push waits; the
    /// `Store` and the ledger signal it. Signalled once more when `Inner` drops, to end the clock.
    pub(super) work: Arc<tokio::sync::Notify>,
    // A reservation waits for any accepted prompt to finish before its caller stops Agents.
    pub(super) delivery: tokio::sync::RwLock<()>,
    /// B39: the Messages being written to an inbox by this Daemon run, so no second `idle`
    /// writes them again. A Message in flight at a kill is not in it.
    pub(super) typing: Mutex<std::collections::HashSet<u32>>,
    /// Successful writes in this Daemon run; recovered flights may need repeat closure.
    pub(super) inbox_written: Mutex<std::collections::HashSet<u32>>,
    /// U6248a: Messages written again after a missed receipt; their repeat check is skipped.
    pub(super) rewrite: Mutex<std::collections::HashSet<u32>>,
    /// DCL8: the Attempts of a Door whose batch already carried the open-Job snapshot.
    pub(super) snapshotted: Mutex<std::collections::HashSet<(String, i64)>>,
    /// DCL1: the delivery failures of each receiver.
    pub(super) failures: Mutex<failure::Failures>,
    /// OC8721: bumped by each event that can change a receiver's eligibility, so the sweep reads
    /// the Rail only when this moved.
    pub(super) rail_changes: std::sync::atomic::AtomicU64,
    /// OC8721: the `(rail_changes, pending stamp)` of the last sweep pass that found no eligible receiver.
    pub(super) sweep_quiet: Mutex<Option<(u64, (i64, i64))>>,
    /// U6260a: why each `pending` Message waits, until it is written.
    pub(super) waiting: Mutex<std::collections::HashMap<u32, &'static str>>,
    /// B50: the transport of every Message to an Agent; without one nothing is delivered.
    pub(super) inbox: std::sync::OnceLock<Arc<dyn NoteInbox>>,
}

impl Drop for Inner {
    fn drop(&mut self) {
        self.work.notify_one();
    }
}

impl Messages {
    /// `dir` is the Project's data folder (N1). `bus` is for events no call caused, and is
    /// how this module learns a Kind changed (it reads `agent.status`). `agents` answers
    /// `rail.tree` through the existing RPC module interface.
    pub fn open(dir: &Path, bus: Bus, agents: Arc<dyn Module>) -> Result<Self, OpenError> {
        let env = Env::system(Arc::new(provenance::Touches::in_memory()?));
        let messages = Self::open_with(dir, bus, agents, env)?;
        messages.listen();
        Ok(messages)
    }

    /// Open with the Daemon's Touch log and clock. Call `listen` after owner recovery,
    /// before serving requests, so reconciliation observes verified surviving receivers.
    pub fn open_with(
        dir: &Path,
        bus: Bus,
        agents: Arc<dyn Module>,
        env: Env,
    ) -> Result<Self, OpenError> {
        let events = bus.subscribe();
        let store = Store::open(dir)?;
        let pushes = pushes::Ledger::load(&store.db);
        let work = Arc::clone(&store.work);
        let inner = Arc::new(Inner {
            store: Mutex::new(store),
            agents,
            bus,
            listener_started: std::sync::Once::new(),
            events: Mutex::new(Some(events)),
            touches: env.touches,
            clock: env.clock,
            fault: env.fault,
            #[cfg(test)]
            completed: tokio::sync::broadcast::channel(32).0,
            pushes: tokio::sync::Mutex::new(pushes),
            comparing: tokio::sync::Mutex::new(()),
            work,
            delivery: tokio::sync::RwLock::default(),
            typing: Mutex::default(),
            inbox_written: Mutex::default(),
            snapshotted: Mutex::default(),
            rewrite: Mutex::default(),
            failures: Mutex::default(),
            waiting: Mutex::default(),
            rail_changes: std::sync::atomic::AtomicU64::new(0),
            sweep_quiet: Mutex::new(None),
            inbox: std::sync::OnceLock::new(),
        });
        Ok(Self { inner })
    }

    /// Reconcile verified owners before any fresh Status can race the restart binding reset.
    pub async fn recover(&self) -> Result<(), Error> {
        if !super::delivery::resync(&self.inner).await {
            return Err(Error::internal(
                "could not reconcile recovered Message receivers",
            ));
        }
        self.listen();
        Ok(())
    }

    /// Start lifecycle reconciliation after the receiver owners have been recovered.
    pub fn listen(&self) {
        if tokio::runtime::Handle::try_current().is_ok() {
            start_listener(&self.inner);
        }
    }

    /// One pass of the push clock: the digests whose window ended, then the overdue retries.
    /// Returns when the next is due, `None` when only an event can change what a pass does.
    pub async fn clock_pass(&self) -> Option<i64> {
        let pushing = crate::pushes::flush(&self.inner).await;
        let retrying = crate::failure::sweep(&self.inner).await;
        pushing.into_iter().chain(retrying).min()
    }

    pub(super) fn store(&self) -> Result<MutexGuard<'_, Store>, Error> {
        Ok(lock(&self.inner.store))
    }
}

/// Takes the store lock, whatever panicked while it was taken before: a writer's transaction
/// rolls back with its panic (`Store::atomically`), so the Store it guards is whole (B28).
pub(super) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Runs `Env::fault` for `op` inside the store lock.
pub(super) fn trip(inner: &Inner, op: &str) -> Result<(), Error> {
    let _store = lock(&inner.store);
    (inner.fault)(op)
}

pub(super) fn log_failure(op: &str, cause: &str) {
    log::warn!("rupd: messages: {op} failed: {cause}");
}

fn cause_of(panic: Box<dyn std::any::Any + Send>) -> String {
    match panic.downcast::<String>() {
        Ok(text) => *text,
        Err(other) => other
            .downcast_ref::<&str>()
            .map_or_else(|| "panic".to_owned(), |text| (*text).to_owned()),
    }
}

/// `fut`'s output, or the cause of the panic that ended it, logged once with the operation (B28).
pub(super) async fn guarded<T>(op: &str, fut: impl Future<Output = T> + Send) -> Result<T, Error> {
    struct Guarded<F>(Pin<Box<F>>);
    impl<F: Future> Future for Guarded<F> {
        type Output = Result<F::Output, Error>;
        fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
            match catch_unwind(AssertUnwindSafe(|| self.0.as_mut().poll(cx))) {
                Ok(Poll::Ready(value)) => Poll::Ready(Ok(value)),
                Ok(Poll::Pending) => Poll::Pending,
                Err(panic) => Poll::Ready(Err(Error::Internal(cause_of(panic)))),
            }
        }
    }
    let result = Guarded(Box::pin(fut)).await;
    if let Err(cause) = &result {
        log_failure(op, &cause.to_string());
    }
    result
}
