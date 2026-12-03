//! A8473b: the Daemon drains the Spool its hooks wrote. Each Agent's lines apply in `seq` order, one
//! at a time, and an Agent's slow report never holds another's. A line leaves the Spool once the
//! Daemon answered it; the Mark (MC20) makes a line applied before a crash a no-op when it replays.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::Value;

/// How long the Daemon waits before it looks at the Spool again.
const POLL: Duration = Duration::from_millis(100);

/// Apply every pending line once: `Ok` removes it, an error reply is reported on stderr and removes
/// it too (a gone Agent never blocks the lines behind it), and no answer leaves it and the Agent's
/// later lines for the next pass. Returns how many lines left the Spool.
pub async fn drain_once(root: &Path, socket: &Path) -> usize {
    let Ok(pending) = rpc::spool::pending(root) else {
        return 0;
    };
    let mut by_agent: BTreeMap<String, Vec<rpc::spool::Entry>> = BTreeMap::new();
    for entry in pending {
        by_agent
            .entry(entry.agent().to_owned())
            .or_default()
            .push(entry);
    }
    let mut agents = tokio::task::JoinSet::new();
    for lines in by_agent.into_values() {
        let (root, socket) = (root.to_owned(), socket.to_owned());
        agents.spawn(async move {
            let mut done = 0;
            for entry in lines {
                let Ok(line) = serde_json::from_str::<Value>(&entry.line) else {
                    continue;
                };
                match crate::bridge::apply(&line, &socket).await {
                    None => break,
                    Some(Ok(())) => {}
                    Some(Err(why)) => {
                        let _ = std::io::Write::write_fmt(
                            &mut std::io::stderr(),
                            format_args!("rupd: spooled report {} refused: {why}\n", entry.id),
                        );
                    }
                }
                let (root, id) = (root.clone(), entry.id);
                if tokio::task::spawn_blocking(move || rpc::spool::remove(&root, &id))
                    .await
                    .is_ok_and(|removed| removed.is_ok())
                {
                    done += 1;
                }
            }
            done
        });
    }
    let mut total = 0;
    while let Some(done) = agents.join_next().await {
        total += done.unwrap_or(0);
    }
    total
}

/// Drain the Spool for as long as the Daemon runs.
pub async fn run(root: PathBuf, socket: PathBuf) {
    let mut ticks = tokio::time::interval(POLL);
    ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        ticks.tick().await;
        drain_once(&root, &socket).await;
    }
}
