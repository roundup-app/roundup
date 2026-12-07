//! AMG2–AMG4, AMG8: starts the memory guard's sampler, tells the Agent and its Door of each end,
//! and logs each ended Agent whose left processes it ended.

use std::collections::HashSet;

use agents::guard::{self, End, Live};
use contracts::Actor;
use contracts::agent::NodeKind;
use serde_json::json;

use crate::Daemon;
use crate::digest::Reader;

impl Daemon {
    /// Start the sampler on its own thread, and a task that sends each end's note. The thread
    /// lives as long as the Daemon process. `retained` are the sockets this Daemon also answers
    /// on for programs an earlier run started; call it after the reattach, so a retained Agent
    /// is live before the sampler first looks (AMG8).
    pub fn start_memory_guard(&self, retained: &[std::path::PathBuf]) -> std::io::Result<()> {
        let (ends, mut ended) = tokio::sync::mpsc::unbounded_channel::<End>();
        let (counts, mut counted) = tokio::sync::mpsc::unbounded_channel::<(String, usize)>();
        let agents = std::sync::Arc::clone(&self.agents);
        let named = std::sync::Arc::clone(&self.agents);
        let live = std::sync::Arc::clone(&self.agents);
        // AMG6: Agents inherit the Daemon's `RUPD_SOCKET`; no other Daemon's Agent is this guard's.
        let sockets = std::iter::once(rpc::socket_path()?)
            .chain(retained.iter().cloned())
            .map(std::path::PathBuf::into_os_string)
            .collect();
        let source = Live::new(
            sockets,
            self.agents.claude_program(),
            move || {
                agents
                    .running_programs()
                    .into_iter()
                    .map(|(_, pid)| pid)
                    .collect::<HashSet<u32>>()
            },
            move || live.live_agents(),
        );
        guard::spawn(
            source,
            self.observers.memory_budget,
            true,
            guard::every_second(),
            move |end| {
                named.note_guard_end(&end.agent);
                let _ = ends.send(end);
            },
            move |agent, n| {
                let _ = counts.send((agent, n));
            },
        )?;
        // AMG4: the sampler hands the count over, so its thread writes no log.
        tokio::spawn(async move {
            while let Some((agent, n)) = counted.recv().await {
                eprintln!("rupd: ended {n} processes left by Agent {agent}");
            }
        });
        let reader = self.reader();
        tokio::spawn(async move {
            while let Some(end) = ended.recv().await {
                tell(&reader, &end).await;
            }
        });
        Ok(())
    }
}

/// The note to the Agent whose process ended, and to the Door it belongs to: one each.
async fn tell(reader: &Reader, end: &End) {
    let body = end.note();
    let mut targets = vec![(end.agent.clone(), body.clone())];
    if let Ok(nodes) = reader.rail().await {
        let mut at = nodes.iter().find(|n| n.id == end.agent);
        while let Some(node) = at {
            if node.kind() == NodeKind::Workstream {
                targets.push((node.id.clone(), format!("Agent {}: {body}", end.agent)));
                break;
            }
            at = node
                .parent
                .as_ref()
                .and_then(|parent| nodes.iter().find(|n| &n.id == parent));
        }
    }
    for (to, body) in targets {
        let sent = reader
            .call::<contracts::message::Message>(
                "message",
                "message.send",
                json!({"to": to, "kind": "note", "body": body}),
                Actor::daemon(),
            )
            .await;
        if let Err(err) = sent {
            eprintln!("memory guard: note to {to} not sent: {err}");
        }
    }
}
