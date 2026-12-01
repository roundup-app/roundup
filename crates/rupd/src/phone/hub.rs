//! PH10: what is encoded and sent to phones, and what is subscribed for them, only while a phone
//! is connected or has that Terminal open.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Weak};

use parking_lot::Mutex;
use tokio::sync::mpsc;

/// Frames waiting for one phone; a phone that reads slower than this drops frames.
const PENDING: usize = 64;

/// Where a Terminal's output goes as it arrives.
pub(crate) type Out = Arc<dyn Fn(&[u8]) + Send + Sync>;

/// Makes the bytes a phone is sent.
pub(crate) trait Encode: Send + Sync {
    fn list(&self, change: &serde_json::Value) -> Vec<u8>;
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "PH4's page opens a Terminal; PH10 holds the rule first"
        )
    )]
    fn output(&self, terminal: &str, bytes: &[u8]) -> Vec<u8>;
}

/// Where a Terminal's output comes from. The returned guard releases the subscription on drop.
pub(crate) trait Source: Send + Sync {
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "PH4's page opens a Terminal; PH10 holds the rule first"
        )
    )]
    fn open(&self, terminal: &str, out: Out) -> Option<Box<dyn Send>>;
}

struct Watched {
    _subscription: Box<dyn Send>,
    phones: HashSet<u32>,
}

#[derive(Default)]
struct Phones {
    next: u32,
    connected: HashMap<u32, mpsc::Sender<Arc<[u8]>>>,
    watched: HashMap<String, Watched>,
}

pub(crate) struct Hub {
    encoder: Arc<dyn Encode>,
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "PH4's page opens a Terminal; PH10 holds the rule first"
        )
    )]
    source: Arc<dyn Source>,
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "PH4's page opens a Terminal; PH10 holds the rule first"
        )
    )]
    me: Weak<Hub>,
    state: Mutex<Phones>,
}

/// A connected phone; dropping it releases whatever it had open.
pub(crate) struct Link {
    hub: Arc<Hub>,
    id: u32,
    pub(crate) frames: mpsc::Receiver<Arc<[u8]>>,
}

impl Drop for Link {
    fn drop(&mut self) {
        let mut state = self.hub.state.lock();
        state.connected.remove(&self.id);
        state.watched.retain(|_, watched| {
            watched.phones.remove(&self.id);
            !watched.phones.is_empty()
        });
    }
}

impl Link {
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "PH4's page opens a Terminal; PH10 holds the rule first"
        )
    )]
    /// The phone opens `terminal`; the first phone to do so subscribes to its output.
    pub(crate) fn open(&self, terminal: &str) {
        let mut state = self.hub.state.lock();
        if let Some(watched) = state.watched.get_mut(terminal) {
            watched.phones.insert(self.id);
            return;
        }
        let hub = self.hub.me.clone();
        let name = terminal.to_owned();
        let out: Out = Arc::new(move |bytes| {
            if let Some(hub) = hub.upgrade() {
                hub.output(&name, bytes);
            }
        });
        if let Some(subscription) = self.hub.source.open(terminal, out) {
            state.watched.insert(
                terminal.to_owned(),
                Watched {
                    _subscription: subscription,
                    phones: HashSet::from([self.id]),
                },
            );
        }
    }

    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "PH4's page opens a Terminal; PH10 holds the rule first"
        )
    )]
    /// The phone closes `terminal`; the last one to do so releases the subscription.
    pub(crate) fn close(&self, terminal: &str) {
        let mut state = self.hub.state.lock();
        if let Some(watched) = state.watched.get_mut(terminal) {
            watched.phones.remove(&self.id);
            if watched.phones.is_empty() {
                state.watched.remove(terminal);
            }
        }
    }
}

impl Hub {
    pub(crate) fn new(encoder: Arc<dyn Encode>, source: Arc<dyn Source>) -> Arc<Self> {
        Arc::new_cyclic(|me| Self {
            encoder,
            source,
            me: me.clone(),
            state: Mutex::default(),
        })
    }

    pub(crate) fn connect(self: &Arc<Self>) -> Link {
        let (tx, frames) = mpsc::channel(PENDING);
        let mut state = self.state.lock();
        state.next += 1;
        let id = state.next;
        state.connected.insert(id, tx);
        Link {
            hub: Arc::clone(self),
            id,
            frames,
        }
    }

    /// A list change: encoded and sent only when a phone is connected.
    pub(crate) fn list_changed(&self, change: &serde_json::Value) {
        if self.state.lock().connected.is_empty() {
            return;
        }
        let frame: Arc<[u8]> = self.encoder.list(change).into();
        for tx in self.state.lock().connected.values() {
            let _ = tx.try_send(Arc::clone(&frame));
        }
    }

    fn output(&self, terminal: &str, bytes: &[u8]) {
        let state = self.state.lock();
        let Some(watched) = state.watched.get(terminal) else {
            return;
        };
        let frame: Arc<[u8]> = self.encoder.output(terminal, bytes).into();
        for id in &watched.phones {
            if let Some(tx) = state.connected.get(id) {
                let _ = tx.try_send(Arc::clone(&frame));
            }
        }
    }
}
