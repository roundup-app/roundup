//! A8473b: the Daemon drains the Spool its hooks wrote. Each Agent's lines apply in `seq` order, one
//! at a time, and an Agent's slow report never holds another's. A line leaves the Spool once the
//! Daemon replied with a result, so a Daemon that does not know the Agent leaves it for its owner; the Mark (MC20) makes a line applied before a crash a no-op when it replays.

use std::collections::{BTreeSet, HashMap};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde_json::Value;

/// How long the Daemon waits before it looks at the Spool again.
const POLL: Duration = Duration::from_millis(100);

/// How long an Agent whose line the Daemon did not accept waits before its next try.
const RETRY: Duration = Duration::from_secs(2);

/// Apply one Agent's pending lines in order: `Ok` removes a line, and an error reply or no answer
/// leaves it and the Agent's later lines for a later pass, since another Project's Daemon may own
/// the Agent. Returns how many lines left the Spool and whether the Agent is caught up.
async fn drain_agent(root: &Path, socket: &Path, agent: &str) -> (usize, bool) {
    let Ok(pending) = rpc::spool::pending(root) else {
        return (0, false);
    };
    let mut done = 0;
    for entry in pending.into_iter().filter(|e| e.agent() == agent) {
        let Ok(line) = serde_json::from_str::<Value>(&entry.line) else {
            continue;
        };
        match crate::bridge::apply(&line, socket).await {
            Some(Ok(())) => {}
            Some(Err(refused)) if removed(&refused, agent, socket).await => {
                let _ = writeln!(
                    std::io::stderr(),
                    "rupd: spool line {} dropped: Agent {agent} was removed",
                    entry.id
                );
            }
            _ => return (done, false),
        }
        let (root, id) = (root.to_owned(), entry.id);
        if !tokio::task::spawn_blocking(move || rpc::spool::remove(&root, &id))
            .await
            .is_ok_and(|removed| removed.is_ok())
        {
            return (done, false);
        }
        done += 1;
    }
    (done, true)
}

/// A8535, A8551: the Daemon answered `not_found` for this Agent and its Rail, once it lists nodes,
/// holds none for it. Any other refusal leaves the line for the Daemon that owns the Agent.
async fn removed(refused: &crate::bridge::Refused, agent: &str, socket: &Path) -> bool {
    refused.code == Some(rpc::code::NOT_FOUND)
        && refused.text.contains(&format!("agent {agent}"))
        && crate::bridge::rail_lacks(agent, socket).await
}

fn agents(root: &Path) -> BTreeSet<String> {
    rpc::spool::pending(root)
        .unwrap_or_default()
        .iter()
        .map(|entry| entry.agent().to_owned())
        .collect()
}

/// Apply every pending line once, the Agents side by side. Returns how many lines left the Spool.
pub async fn drain_once(root: &Path, socket: &Path) -> usize {
    let mut workers = tokio::task::JoinSet::new();
    for agent in agents(root) {
        let (root, socket) = (root.to_owned(), socket.to_owned());
        workers.spawn(async move { drain_agent(&root, &socket, &agent).await.0 });
    }
    let mut total = 0;
    while let Some(done) = workers.join_next().await {
        total += done.unwrap_or(0);
    }
    total
}

/// Drain the Spool for as long as the Daemon runs. Each Agent has its own worker, started when its
/// first line appears and never joined with another's, so one Agent's slow answer holds only its
/// own lines. An Agent whose worker could not finish is tried again after `RETRY`.
pub async fn run(root: PathBuf, socket: PathBuf) {
    let mut ticks = tokio::time::interval(POLL);
    ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    let mut workers: HashMap<String, tokio::task::JoinHandle<bool>> = HashMap::new();
    let mut retry_at: HashMap<String, Instant> = HashMap::new();
    loop {
        ticks.tick().await;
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
        for agent in agents(&root) {
            if workers.contains_key(&agent)
                || retry_at.get(&agent).is_some_and(|at| *at > Instant::now())
            {
                continue;
            }
            retry_at.remove(&agent);
            let (root, socket, name) = (root.clone(), socket.clone(), agent.clone());
            workers.insert(
                agent,
                tokio::spawn(async move { drain_agent(&root, &socket, &name).await.1 }),
            );
        }
    }
}
