//! A8473b: the Daemon drains the Spool its hooks wrote. Each Agent's lines apply in `seq` order, one
//! at a time, and an Agent's slow report never holds another's. A line leaves the Spool once the
//! Daemon replied with a result, so a Daemon that does not know the Agent leaves it for its owner; the Mark (MC20) makes a line applied before a crash a no-op when it replays.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::Value;

/// How long the Daemon waits before it looks again at a Spool with Agents' workers running.
const POLL: Duration = Duration::from_millis(100);

/// IC8900c: how long an idle queue goes unread when no filesystem event arrives, to repair a
/// dropped event.
const REPAIR: Duration = Duration::from_secs(30);

static SCANS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// How many times a queue folder was read since the process started.
pub fn scans() -> usize {
    SCANS.load(std::sync::atomic::Ordering::Relaxed)
}

/// How long an Agent whose line the Daemon did not accept waits before its next try.
const RETRY: Duration = Duration::from_secs(2);

/// Apply one Agent's items in order: `Ok` removes an item, and an error reply or no answer leaves
/// it and the Agent's later items for a later pass, since another Project's Daemon may own the
/// Agent; a `not_found` for the Agent itself drops the item, since the Daemon removed it. The items
/// come from the pass's one read of the queue. Returns how many items left the queue and whether the
/// Agent is caught up.
async fn drain_agent(
    queue: &Path,
    socket: &Path,
    agent: &str,
    items: Vec<rpc::spool::Entry>,
) -> (usize, bool) {
    let mut done = 0;
    for entry in items {
        let Ok(text) = entry.line() else {
            return (done, false);
        };
        let Ok(line) = serde_json::from_str::<Value>(&text) else {
            continue;
        };
        drop(text);
        match crate::bridge::apply(&line, socket).await {
            Some(Ok(())) => {}
            Some(Err(error)) if removed(&error, agent, socket).await => {
                eprintln!(
                    "spool: dropped {}, the Daemon has removed its Agent {agent}",
                    entry.id
                );
            }
            _ => return (done, false),
        }
        let (queue, id) = (queue.to_owned(), entry.id);
        if !tokio::task::spawn_blocking(move || rpc::spool::remove(&queue, &id))
            .await
            .is_ok_and(|removed| removed.is_ok())
        {
            return (done, false);
        }
        done += 1;
    }
    (done, true)
}

/// A8535, A8551, SP8684d: the Daemon answered `not_found` for this very Agent, by code and never by
/// message, and its Rail, once it lists nodes, holds none for it, so no later try can apply its items.
async fn removed(error: &rpc::RpcError, agent: &str, socket: &Path) -> bool {
    error.code == rpc::code::NOT_FOUND && crate::bridge::rail_lacks(agent, socket).await
}

/// This Daemon's owed items, by Agent: one read of its own queue, names only.
fn owed(queue: &Path) -> BTreeMap<String, Vec<rpc::spool::Entry>> {
    SCANS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let mut by_agent: BTreeMap<String, Vec<rpc::spool::Entry>> = BTreeMap::new();
    for entry in rpc::spool::pending(queue).unwrap_or_default() {
        by_agent
            .entry(entry.agent().to_owned())
            .or_default()
            .push(entry);
    }
    by_agent
}

/// Apply every owed item once, the Agents side by side. Returns how many items left the queue.
pub async fn drain_once(root: &Path, socket: &Path) -> usize {
    let queue = rpc::spool::queue(root, socket);
    let mut workers = tokio::task::JoinSet::new();
    for (agent, items) in owed(&queue) {
        let (queue, socket) = (queue.clone(), socket.to_owned());
        workers.spawn(async move { drain_agent(&queue, &socket, &agent, items).await.0 });
    }
    let mut total = 0;
    while let Some(done) = workers.join_next().await {
        total += done.unwrap_or(0);
    }
    total
}

/// Drain this Daemon's queue for as long as it runs. Each Agent has its own worker, started when
/// its first item appears and never joined with another's, so one Agent's slow answer holds only
/// its own items. An Agent whose worker could not finish is tried again after `RETRY`. The queue is
/// read when its folder changes, while a worker runs, when a retry falls due and every `REPAIR`.
pub async fn run(root: PathBuf, socket: PathBuf) {
    run_on(root, socket, true).await;
}

/// `run` without the filesystem watch: only the repair pass and the workers' own polls wake it.
pub async fn run_repair_only(root: PathBuf, socket: PathBuf) {
    run_on(root, socket, false).await;
}

async fn run_on(root: PathBuf, socket: PathBuf, watch: bool) {
    use notify::Watcher;
    const EXPIRY_PASS: std::time::Duration = std::time::Duration::from_secs(60 * 60);
    let queue = rpc::spool::queue(&root, &socket);
    let (events, mut changed) = tokio::sync::mpsc::unbounded_channel::<()>();
    // `events` stays alive here, so a watcher that never starts leaves `changed` pending.
    let sender = events.clone();
    // Reading the folder is an access event itself, so an access never wakes the drain.
    let mut watcher = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
        if event.map_or(true, |e| !e.kind.is_access()) {
            let _ = sender.send(());
        }
    })
    .ok()
    .filter(|_| watch);
    let mut watched: Option<PathBuf> = None;
    let mut workers: HashMap<String, tokio::task::JoinHandle<bool>> = HashMap::new();
    let mut retry_at: HashMap<String, Instant> = HashMap::new();
    let mut last_expiry: Option<Instant> = None;
    loop {
        // The queue is made by the first line spooled, never by the Daemon, so until then its
        // nearest existing parent is watched and the watch moves down as the folders appear.
        // A folder made while its parent was being watched raises no event, so the nearest
        // parent is found again until it stays the one watched.
        while let Some(watcher) = &mut watcher
            && let Some(target) = queue.ancestors().find(|p| p.is_dir())
            && watched.as_deref() != Some(target)
        {
            if let Some(old) = watched.take() {
                let _ = watcher.unwatch(&old);
            }
            if watcher
                .watch(target, notify::RecursiveMode::NonRecursive)
                .is_err()
            {
                break;
            }
            watched = Some(target.to_owned());
        }
        if last_expiry.is_none_or(|at| at.elapsed() >= EXPIRY_PASS) {
            last_expiry = Some(Instant::now());
            let (root, own) = (root.clone(), queue.clone());
            let _ = tokio::task::spawn_blocking(move || {
                rpc::spool::expire(&root, &own, rpc::spool::EXPIRY)
            })
            .await;
        }
        tick(&queue, &socket, &mut workers, &mut retry_at).await;
        let wait = if !workers.is_empty() {
            POLL
        } else {
            retry_at
                .values()
                .min()
                .map_or(REPAIR, |at| at.saturating_duration_since(Instant::now()))
                .min(REPAIR)
        };
        tokio::select! {
            _ = changed.recv() => while changed.try_recv().is_ok() {},
            () = tokio::time::sleep(wait) => {}
        }
    }
}

/// One pass: collect the finished workers and start one for each Agent that has items owed.
pub async fn tick(
    queue: &Path,
    socket: &Path,
    workers: &mut HashMap<String, tokio::task::JoinHandle<bool>>,
    retry_at: &mut HashMap<String, Instant>,
) {
    let finished: Vec<String> = workers
        .iter()
        .filter(|(_, worker)| worker.is_finished())
        .map(|(agent, _)| agent.clone())
        .collect();
    for agent in finished {
        if let Some(worker) = workers.remove(&agent)
            && !worker.await.unwrap_or(false)
        {
            retry_at.insert(agent, Instant::now() + RETRY);
        }
    }
    for (agent, items) in owed(queue) {
        if workers.contains_key(&agent)
            || retry_at.get(&agent).is_some_and(|at| *at > Instant::now())
        {
            continue;
        }
        retry_at.remove(&agent);
        let (queue, socket, name) = (queue.to_owned(), socket.to_owned(), agent.clone());
        workers.insert(
            agent,
            tokio::spawn(async move { drain_agent(&queue, &socket, &name, items).await.1 }),
        );
    }
}

/// SP8684j: bind a socket path a retained program still calls, and drain its queue. A path that
/// fails to bind gets no drain; returns whether it is served.
pub async fn serve_old_path(daemon: &Arc<crate::Daemon>, root: &Path, old: PathBuf) -> bool {
    if old.exists() && tokio::net::UnixStream::connect(&old).await.is_err() {
        let _ = std::fs::remove_file(&old);
    }
    let Ok(extra) = tokio::net::UnixListener::bind(&old) else {
        return false;
    };
    tokio::spawn(crate::accept(extra, Arc::clone(daemon)));
    tokio::spawn(run(root.to_owned(), old));
    true
}
