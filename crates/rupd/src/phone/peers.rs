//! PH12: the other Daemons of the Mac. Each lists itself in the shared directory; the one that
//! serves the port reads their Rails and Terminals through their sockets.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use contracts::agent::RailNode;
use rpc::{OutputFrame, RpcError};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::Aborting;
use super::desk::{Others, Project, Seam};
use super::hidden::Flags;
use super::hub::Out;

/// A Daemon of the Mac: its Project, the socket that answers for it and the Project's No phone
/// access flags.
#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Entry {
    pub(crate) project: String,
    pub(crate) cwd: PathBuf,
    pub(crate) socket: PathBuf,
    pub(crate) hidden: PathBuf,
}

pub(crate) struct Peers {
    dir: PathBuf,
    own: Option<Entry>,
}

impl Peers {
    pub(crate) fn new(dir: &Path, own: Option<Entry>) -> Arc<Self> {
        Arc::new(Self {
            dir: dir.join("peers"),
            own,
        })
    }

    fn file(&self, socket: &Path) -> PathBuf {
        let name = hex::encode(socket.as_os_str().as_encoded_bytes());
        self.dir.join(format!("{name}.json"))
    }

    /// Lists this Daemon for the one that serves the port, until `self` drops.
    pub(crate) fn register(&self) -> io::Result<()> {
        let Some(own) = &self.own else { return Ok(()) };
        std::fs::create_dir_all(&self.dir)?;
        std::fs::write(self.file(&own.socket), serde_json::to_vec(own)?)
    }

    fn others(&self) -> Vec<Entry> {
        let Ok(files) = std::fs::read_dir(&self.dir) else {
            return Vec::new();
        };
        let mut found: Vec<Entry> = files
            .flatten()
            .filter_map(|file| std::fs::read(file.path()).ok())
            .filter_map(|bytes| serde_json::from_slice(&bytes).ok())
            .filter(|entry: &Entry| {
                self.own
                    .as_ref()
                    .is_none_or(|own| own.socket != entry.socket)
            })
            .collect();
        found.sort_by(|a, b| a.project.cmp(&b.project));
        found
    }

    /// Follows the Terminal `terminal` of whichever other Daemon runs it, into `out`.
    pub(crate) fn stream(&self, terminal: &str, out: Out) -> Aborting {
        let (terminal, others) = (terminal.to_owned(), self.others());
        Aborting(tokio::spawn(async move {
            for entry in others {
                let Ok(mut client) = rpc::Client::connect(&entry.socket).await else {
                    continue;
                };
                let Some(mut frames) = client.take_output() else {
                    continue;
                };
                if client
                    .request("terminal.output", json!({"id": terminal}))
                    .await
                    .is_err()
                {
                    continue;
                }
                while let Ok(frame) = frames.recv().await {
                    if let OutputFrame::Bytes(event) = frame
                        && let Ok(bytes) = STANDARD.decode(event.data)
                    {
                        out(event.offset, &bytes);
                    }
                }
                return;
            }
        }))
    }
}

impl Drop for Peers {
    fn drop(&mut self) {
        if let Some(own) = &self.own {
            let _ = std::fs::remove_file(self.file(&own.socket));
        }
    }
}

impl Others for Peers {
    fn projects(&self) -> Vec<Project> {
        self.others()
            .into_iter()
            .map(|entry| Project {
                name: entry.project.clone(),
                seam: Arc::new(Elsewhere {
                    file: self.file(&entry.socket),
                    entry,
                }),
            })
            .collect()
    }
}

/// A Project of another Daemon: what the desk asks of its own Daemon, asked over that one's socket.
struct Elsewhere {
    entry: Entry,
    file: PathBuf,
}

impl Elsewhere {
    async fn call<T: serde::de::DeserializeOwned>(
        &self,
        method: &str,
        params: Value,
    ) -> Result<T, RpcError> {
        let client = match rpc::Client::connect(&self.entry.socket).await {
            Ok(client) => client,
            Err(err) => {
                // A Daemon that has ended leaves its listing behind.
                let _ = std::fs::remove_file(&self.file);
                return Err(RpcError::internal(err));
            }
        };
        let value = client.request(method, params).await?;
        serde_json::from_value(value).map_err(RpcError::internal)
    }
}

#[async_trait]
impl Seam for Elsewhere {
    /// PH9: the Project's own No phone access flags are applied here.
    async fn tree(&self) -> Result<Vec<RailNode>, RpcError> {
        let tree: Vec<RailNode> = self.call("rail.tree", Value::Null).await?;
        let flags = Flags::open(&self.entry.hidden);
        Ok(tree
            .iter()
            .filter(|node| !flags.covers(&tree, &node.id))
            .cloned()
            .collect())
    }

    async fn write(&self, terminal: &str, bytes: &[u8]) -> Result<(), RpcError> {
        let params = json!({"id": terminal, "data": STANDARD.encode(bytes)});
        self.call::<Value>("terminal.write", params).await?;
        Ok(())
    }

    async fn size(&self, terminal: &str) -> Result<(u16, u16), RpcError> {
        let snapshot: contracts::terminal::Snapshot = self
            .call("terminal.snapshot", json!({"id": terminal}))
            .await?;
        Ok((snapshot.cols, snapshot.rows))
    }

    async fn snapshot(&self, terminal: &str) -> Result<contracts::terminal::Snapshot, RpcError> {
        self.call("terminal.snapshot", json!({"id": terminal}))
            .await
    }

    async fn resize(&self, terminal: &str, cols: u16, rows: u16) -> Result<(), RpcError> {
        let params = json!({"id": terminal, "cols": cols, "rows": rows});
        self.call::<Value>("terminal.resize", params).await?;
        Ok(())
    }

    async fn start(&self, prompt: &str) -> Result<RailNode, RpcError> {
        let params = json!({"cwd": self.entry.cwd, "prompt": prompt});
        self.call("agent.spawn", params).await
    }
}
