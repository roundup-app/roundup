//! PH3 to PH7: what the Phone page reads and does: the list of Agents that need the user, the
//! live Terminal at the phone's size, typing, Mark done and Start.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use async_trait::async_trait;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use contracts::agent::RailNode;
use contracts::common::Kind;
use contracts::phone::PhoneOpen;
use parking_lot::Mutex;
use rpc::RpcError;
use serde::Serialize;

use super::access::Access;
use super::hub::Hub;

/// What the Daemon gives the desk: the Rail, a Terminal's input and size, and a new Agent.
#[async_trait]
pub(crate) trait Seam: Send + Sync {
    async fn tree(&self) -> Result<Vec<RailNode>, RpcError>;
    async fn write(&self, terminal: &str, bytes: &[u8]) -> Result<(), RpcError>;
    async fn size(&self, terminal: &str) -> Result<(u16, u16), RpcError>;
    async fn resize(&self, terminal: &str, cols: u16, rows: u16) -> Result<(), RpcError>;
    /// PH4: the Terminal's screen as it is now, and the output offset it covers.
    async fn snapshot(&self, terminal: &str) -> Result<contracts::terminal::Snapshot, RpcError>;
    /// A root Agent with `prompt`, with the Project's Model and Effort.
    async fn start(&self, prompt: &str) -> Result<RailNode, RpcError>;
}

/// PH12: a Project of another Daemon of the Mac, read and acted on through that Daemon.
pub(crate) struct Project {
    pub(crate) name: String,
    pub(crate) seam: Arc<dyn Seam>,
}

/// PH12: the other Projects of the Mac, whose Agents the phone lists and opens as it does this one's.
pub(crate) trait Others: Send + Sync {
    fn projects(&self) -> Vec<Project>;
}

#[cfg(test)]
struct Alone;

#[cfg(test)]
impl Others for Alone {
    fn projects(&self) -> Vec<Project> {
        Vec::new()
    }
}

/// PH9 decides which nodes a phone may not see; true for such a node.
pub(crate) type Hidden = Arc<dyn Fn(&str) -> bool + Send + Sync>;

#[derive(Debug)]
pub(crate) enum Refusal {
    /// The Agent neither needs the user nor was started from this phone.
    NotAllowed,
    /// There is no such Agent, Terminal, Project or view.
    Gone,
    Failed,
}

impl From<RpcError> for Refusal {
    fn from(_: RpcError) -> Self {
        Self::Failed
    }
}

#[derive(Serialize)]
pub(crate) struct Row {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) label: String,
    pub(crate) waited_ms: i64,
}

#[derive(Serialize)]
pub(crate) struct Answer {
    pub(crate) name: String,
    pub(crate) at: i64,
}

#[derive(Serialize)]
pub(crate) struct Group {
    pub(crate) project: String,
    pub(crate) waiting: Vec<Row>,
    pub(crate) working: usize,
}

#[derive(Serialize)]
pub(crate) struct Listing {
    pub(crate) projects: Vec<Group>,
    pub(crate) last_answer: Option<Answer>,
}

/// The Agent a phone started and the Terminal it opened on.
#[derive(Serialize)]
pub(crate) struct Started {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) terminal: String,
}

/// A Terminal's size as the App last wanted it, and the phones that have it open at theirs.
struct Sizing {
    app: (u16, u16),
    phones: HashSet<u32>,
    /// The phone whose size the Terminal has: the latest viewer, until the Mac types or it leaves.
    latest: Option<u32>,
}

struct View {
    seam: Arc<dyn Seam>,
    /// The phone's own columns and rows.
    size: (u16, u16),
    terminal: String,
    agent: String,
    name: String,
}

/// PH8: what a phone is told when the Mac ends its view.
pub(crate) const ENDED: &str = "The Mac ended this session";

#[derive(Default)]
struct State {
    /// Agent id to the Attempt and Status revision marked done.
    done: HashMap<String, (String, String)>,
    /// The Agents a phone started in this visit.
    started: HashMap<u32, HashSet<String>>,
    views: HashMap<u32, View>,
    sizes: HashMap<String, Sizing>,
    last_answer: Option<(String, i64)>,
}

pub(crate) struct Desk {
    project: String,
    seam: Arc<dyn Seam>,
    others: Arc<dyn Others>,
    hub: Arc<Hub>,
    access: Arc<Access>,
    hidden: Hidden,
    state: Mutex<State>,
}

/// Milliseconds since the Unix epoch, as a Status's `since` counts them.
pub(crate) fn now_ms() -> i64 {
    i64::try_from(time::OffsetDateTime::now_utc().unix_timestamp_nanos() / 1_000_000)
        .unwrap_or(i64::MAX)
}

/// The bytes the App's keys send: xterm.js's own for each key of the key row.
pub(crate) fn key_bytes(name: &str) -> Option<&'static [u8]> {
    Some(match name {
        "Esc" => b"\x1b",
        "Tab" => b"\t",
        "Up" => b"\x1b[A",
        "Down" => b"\x1b[B",
        "Right" => b"\x1b[C",
        "Left" => b"\x1b[D",
        "Ctrl-C" => b"\x03",
        "Enter" => b"\r",
        _ => return None,
    })
}

fn revision(node: &RailNode) -> (String, String) {
    let part = |ordinal: Option<contracts::agent::Ordinal>| {
        ordinal.map_or_else(String::new, |ordinal| ordinal.to_string())
    };
    (part(node.attempt()), part(node.status_revision()))
}

impl Desk {
    #[cfg(test)]
    pub(crate) fn new(
        project: &str,
        seam: Arc<dyn Seam>,
        hub: Arc<Hub>,
        access: Arc<Access>,
        hidden: Hidden,
    ) -> Arc<Self> {
        Self::among(project, seam, Arc::new(Alone), hub, access, hidden)
    }

    /// PH12: the desk of the Daemon that serves the port, which sees every Project of the Mac.
    pub(crate) fn among(
        project: &str,
        seam: Arc<dyn Seam>,
        others: Arc<dyn Others>,
        hub: Arc<Hub>,
        access: Arc<Access>,
        hidden: Hidden,
    ) -> Arc<Self> {
        Arc::new(Self {
            project: project.to_owned(),
            seam,
            others,
            hub,
            access,
            hidden,
            state: Mutex::default(),
        })
    }

    fn waiting(&self, node: &RailNode) -> bool {
        node.status().is_some_and(|s| s.kind == Kind::NeedsYou)
            && !self
                .state
                .lock()
                .done
                .get(&node.id)
                .is_some_and(|d| *d == revision(node))
    }

    /// This Daemon's Project first, then the others of the Mac; one that cannot be reached has no
    /// Agents.
    fn projects(&self) -> Vec<Project> {
        let mut all = vec![Project {
            name: self.project.clone(),
            seam: Arc::clone(&self.seam),
        }];
        all.extend(self.others.projects());
        all
    }

    async fn agent(&self, id: &str) -> Result<(RailNode, Arc<dyn Seam>), Refusal> {
        for (at, project) in self.projects().into_iter().enumerate() {
            let tree = match project.seam.tree().await {
                Ok(tree) => tree,
                Err(err) if at == 0 => return Err(err.into()),
                Err(_) => continue,
            };
            let found = tree.into_iter().find(|node| {
                node.id == id
                    && node.kind() == contracts::agent::NodeKind::Agent
                    && (at > 0 || !(self.hidden)(&node.id))
            });
            if let Some(node) = found {
                return Ok((node, project.seam));
            }
        }
        Err(Refusal::Gone)
    }

    /// PH3: every Agent that needs the user, longest wait first, and the Agents still working.
    pub(crate) async fn list(&self, now_ms: i64) -> Result<Listing, RpcError> {
        let mut projects = Vec::new();
        for (at, project) in self.projects().into_iter().enumerate() {
            let tree = match project.seam.tree().await {
                Ok(tree) => tree,
                Err(err) if at == 0 => return Err(err),
                Err(_) => continue,
            };
            let mut waiting = Vec::new();
            let mut working = 0;
            for node in tree {
                if node.kind() != contracts::agent::NodeKind::Agent
                    || (at == 0 && (self.hidden)(&node.id))
                {
                    continue;
                }
                let Some(status) = node.status() else {
                    continue;
                };
                if status.kind == Kind::Working {
                    working += 1;
                } else if self.waiting(&node) {
                    waiting.push((
                        status.since,
                        Row {
                            id: node.id.clone(),
                            name: node.name.clone(),
                            label: status.label.clone(),
                            waited_ms: now_ms.saturating_sub(status.since),
                        },
                    ));
                }
            }
            waiting.sort_by_key(|(since, _)| *since);
            projects.push(Group {
                project: project.name,
                waiting: waiting.into_iter().map(|(_, row)| row).collect(),
                working,
            });
        }
        let last_answer = self
            .state
            .lock()
            .last_answer
            .clone()
            .map(|(name, at)| Answer { name, at });
        Ok(Listing {
            projects,
            last_answer,
        })
    }

    /// PH4: the phone opens an Agent's Terminal at its own size.
    pub(crate) async fn open(
        &self,
        phone: u32,
        agent: &str,
        cols: u16,
        rows: u16,
    ) -> Result<String, Refusal> {
        let (node, seam) = self.agent(agent).await?;
        let mine = {
            let state = self.state.lock();
            state
                .started
                .get(&phone)
                .is_some_and(|started| started.contains(agent))
                // The phone looks at it now: it opens the Terminal again when its connection or
                // the Agent's Terminal changed, whatever the Agent's Status is by then.
                || state.views.get(&phone).is_some_and(|view| view.agent == agent)
        };
        if !mine && !self.waiting(&node) {
            return Err(Refusal::NotAllowed);
        }
        let terminal = node.terminal_id().ok_or(Refusal::Gone)?;
        self.close(phone).await;
        let kept = self
            .state
            .lock()
            .sizes
            .get(&terminal)
            .map(|sizing| sizing.app);
        let app = match kept {
            Some(app) => app,
            None => seam.size(&terminal).await?,
        };
        if !self.hub.open(phone, &terminal) {
            return Err(Refusal::Gone);
        }
        if let Err(err) = seam.resize(&terminal, cols, rows).await {
            self.hub.close(phone, &terminal);
            return Err(err.into());
        }
        // The screen is cut after the resize, which reflows it; the output kept since the
        // subscription covers whatever the program draws from then on.
        let screen = seam
            .snapshot(&terminal)
            .await
            .ok()
            .and_then(|snap| Some((snap.after, STANDARD.decode(snap.data).ok()?)));
        self.hub.draw(
            phone,
            &terminal,
            screen
                .as_ref()
                .map(|(after, data)| (*after, data.as_slice())),
        );
        {
            let mut state = self.state.lock();
            let sizing = state.sizes.entry(terminal.clone()).or_insert(Sizing {
                app,
                phones: HashSet::new(),
                latest: None,
            });
            sizing.phones.insert(phone);
            sizing.latest = Some(phone);
            state.views.insert(
                phone,
                View {
                    seam,
                    size: (cols, rows),
                    terminal: terminal.clone(),
                    agent: node.id.clone(),
                    name: node.name.clone(),
                },
            );
        }
        self.access.set_open(
            phone,
            Some(PhoneOpen {
                agent: node.id.clone(),
                name: node.name.clone(),
            }),
        );
        Ok(terminal)
    }

    /// PH4: the phone closes, locks or drops; the App's size returns once no phone has it open.
    pub(crate) async fn close(&self, phone: u32) {
        let (view, resize) = {
            let mut state = self.state.lock();
            let Some(view) = state.views.remove(&phone) else {
                return;
            };
            let State { views, sizes, .. } = &mut *state;
            let mut resize = None;
            if let Some(sizing) = sizes.get_mut(&view.terminal) {
                sizing.phones.remove(&phone);
                if sizing.phones.is_empty() {
                    resize = Some(sizing.app);
                } else if sizing.latest == Some(phone) {
                    // The latest viewer left; the Terminal takes the size of one still looking.
                    let next = sizing.phones.iter().min().copied();
                    sizing.latest = next;
                    resize = next.and_then(|next| views.get(&next)).map(|next| next.size);
                }
            }
            if resize.is_some()
                && sizes
                    .get(&view.terminal)
                    .is_some_and(|s| s.phones.is_empty())
            {
                sizes.remove(&view.terminal);
            }
            (view, resize)
        };
        self.hub.close(phone, &view.terminal);
        self.access.set_open(phone, None);
        if let Some((cols, rows)) = resize {
            // A Terminal that has since exited has no size to give back.
            let _ = view.seam.resize(&view.terminal, cols, rows).await;
        }
    }

    /// PH4: the App resizes `terminal`. While a phone is the latest viewer the Terminal keeps the
    /// phone's size and the App's wish waits for the phone to leave or the Mac to type.
    pub(crate) async fn app_resized(
        &self,
        terminal: &str,
        cols: u16,
        rows: u16,
    ) -> Result<(), RpcError> {
        let kept = {
            let mut state = self.state.lock();
            let sizing = self.here(&mut state, terminal);
            sizing.map(|sizing| {
                sizing.app = (cols, rows);
                sizing.latest.is_some()
            })
        };
        if kept == Some(true) {
            return Ok(());
        }
        self.seam.resize(terminal, cols, rows).await
    }

    /// PH4: the Mac sends input to `terminal`; the App's latest wanted size applies at once.
    pub(crate) async fn app_typed(&self, terminal: &str) {
        let wanted = {
            let mut state = self.state.lock();
            self.here(&mut state, terminal)
                .and_then(|sizing| sizing.latest.take().map(|_| sizing.app))
        };
        if let Some((cols, rows)) = wanted {
            let _ = self.seam.resize(terminal, cols, rows).await;
        }
    }

    /// The sizing of a Terminal of this Daemon that a phone has open; another Daemon's Terminal of
    /// the same number is not it.
    fn here<'a>(&self, state: &'a mut State, terminal: &str) -> Option<&'a mut Sizing> {
        let ours = state.views.values().any(|view| {
            view.terminal == terminal
                && std::ptr::addr_eq(Arc::as_ptr(&view.seam), Arc::as_ptr(&self.seam))
        });
        if ours {
            state.sizes.get_mut(terminal)
        } else {
            None
        }
    }

    /// PH8: the Mac closes that phone's view and tells it so; false when it has none open.
    pub(crate) async fn end(&self, phone: u32) -> bool {
        if !self.state.lock().views.contains_key(&phone) {
            return false;
        }
        self.hub.tell_ended(phone, ENDED);
        self.close(phone).await;
        true
    }

    /// PH9, PH15: ends the view of every phone looking at a node that is now hidden, here or by
    /// the Daemon of its Project, whose seam no longer lists it.
    pub(crate) async fn end_hidden(&self) {
        let views: Vec<(u32, String, Arc<dyn Seam>)> = self
            .state
            .lock()
            .views
            .iter()
            .map(|(phone, view)| (*phone, view.agent.clone(), Arc::clone(&view.seam)))
            .collect();
        for (phone, agent, seam) in views {
            let gone = (self.hidden)(&agent)
                || seam
                    .tree()
                    .await
                    .is_ok_and(|tree| !tree.iter().any(|node| node.id == agent));
            if gone {
                self.end(phone).await;
            }
        }
    }

    /// PH4: tells each phone whose Agent now has another Terminal (it restarted) to open it.
    pub(crate) async fn follow_restarts(&self) {
        let views: Vec<(u32, String, String, Arc<dyn Seam>)> = self
            .state
            .lock()
            .views
            .iter()
            .map(|(phone, view)| {
                (
                    *phone,
                    view.agent.clone(),
                    view.terminal.clone(),
                    Arc::clone(&view.seam),
                )
            })
            .collect();
        for (phone, agent, terminal, seam) in views {
            let Ok(tree) = seam.tree().await else {
                continue;
            };
            let current = tree
                .iter()
                .find(|node| node.id == agent)
                .and_then(RailNode::terminal_id);
            if current.is_some_and(|current| current != terminal) {
                self.hub.tell_moved(phone);
            }
        }
    }

    /// PH8: each phone with an Agent's Terminal open, and that Agent.
    pub(crate) fn looking(&self) -> Vec<(u32, String)> {
        let mut looking: Vec<_> = self
            .state
            .lock()
            .views
            .iter()
            .map(|(phone, view)| (*phone, view.agent.clone()))
            .collect();
        looking.sort();
        looking
    }

    /// PH5: typed text, or a key of the key row, goes to the Terminal the phone has open.
    pub(crate) async fn write(&self, phone: u32, bytes: &[u8]) -> Result<(), Refusal> {
        let (seam, terminal, name) = {
            let state = self.state.lock();
            let view = state.views.get(&phone).ok_or(Refusal::Gone)?;
            (
                Arc::clone(&view.seam),
                view.terminal.clone(),
                view.name.clone(),
            )
        };
        self.retake(phone).await;
        seam.write(&terminal, bytes).await?;
        self.state.lock().last_answer = Some((name, now_ms()));
        Ok(())
    }

    /// PH4: input from a phone makes it the latest viewer, so the Terminal takes its size.
    async fn retake(&self, phone: u32) {
        let retake = {
            let mut state = self.state.lock();
            let State { views, sizes, .. } = &mut *state;
            views.get(&phone).and_then(|view| {
                let sizing = sizes.get_mut(&view.terminal)?;
                (sizing.latest != Some(phone)).then(|| {
                    sizing.latest = Some(phone);
                    (Arc::clone(&view.seam), view.terminal.clone(), view.size)
                })
            })
        };
        if let Some((seam, terminal, (cols, rows))) = retake {
            let _ = seam.resize(&terminal, cols, rows).await;
        }
    }

    /// PH6: clears the Agent's `needs-you` as the App's Mark done does, and sends it nothing.
    pub(crate) async fn mark_done(&self, agent: &str) -> Result<(), Refusal> {
        let (node, _) = self.agent(agent).await?;
        if !node.status().is_some_and(|s| s.kind == Kind::NeedsYou) {
            return Err(Refusal::NotAllowed);
        }
        self.state
            .lock()
            .done
            .insert(node.id.clone(), revision(&node));
        Ok(())
    }

    /// PH6: Undo restores the row.
    pub(crate) fn undo(&self, agent: &str) {
        self.state.lock().done.remove(agent);
    }

    /// PH7: a root Agent in the Project, whose live Terminal the phone then opens.
    pub(crate) async fn start(
        &self,
        phone: u32,
        project: &str,
        prompt: &str,
        cols: u16,
        rows: u16,
    ) -> Result<Started, Refusal> {
        let seam = self
            .projects()
            .into_iter()
            .find(|candidate| candidate.name == project)
            .map(|found| found.seam)
            .ok_or(Refusal::Gone)?;
        if prompt.trim().is_empty() {
            return Err(Refusal::NotAllowed);
        }
        let node = seam.start(prompt).await?;
        self.state
            .lock()
            .started
            .entry(phone)
            .or_default()
            .insert(node.id.clone());
        let terminal = self.open(phone, &node.id, cols, rows).await?;
        Ok(Started {
            id: node.id.clone(),
            name: node.name.clone(),
            terminal,
        })
    }
}
