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
    fn output(&self, terminal: &str, bytes: &[u8]) -> Vec<u8>;
    /// PH8: what a phone is sent when the Mac ends its view.
    fn ended(&self, message: &str) -> Vec<u8> {
        format!(
            "event: ended\ndata: {}\n\n",
            serde_json::json!({"message": message})
        )
        .into_bytes()
    }
}

/// Where a Terminal's output comes from. The returned guard releases the subscription on drop.
pub(crate) trait Source: Send + Sync {
    fn open(&self, terminal: &str, out: Out) -> Option<Box<dyn Send>>;
}

struct Watched {
    _subscription: Box<dyn Send>,
    phones: HashSet<u32>,
}

#[derive(Default)]
struct Phones {
    #[cfg(test)]
    next: u32,
    connected: HashMap<u32, mpsc::Sender<Arc<[u8]>>>,
    watched: HashMap<String, Watched>,
}

pub(crate) struct Hub {
    encoder: Arc<dyn Encode>,
    source: Arc<dyn Source>,
    me: Weak<Hub>,
    state: Mutex<Phones>,
}

/// A connected phone; dropping it releases whatever it had open.
pub(crate) struct Link {
    hub: Arc<Hub>,
    id: u32,
    sender: mpsc::Sender<Arc<[u8]>>,
    pub(crate) frames: mpsc::Receiver<Arc<[u8]>>,
}

impl Drop for Link {
    fn drop(&mut self) {
        let mut state = self.hub.state.lock();
        // A phone that connected again took this id over; its view is not this link's to end.
        if !state
            .connected
            .get(&self.id)
            .is_some_and(|tx| tx.same_channel(&self.sender))
        {
            return;
        }
        state.connected.remove(&self.id);
        state.watched.retain(|_, watched| {
            watched.phones.remove(&self.id);
            !watched.phones.is_empty()
        });
    }
}

#[cfg(test)]
impl Link {
    /// The phone opens `terminal`.
    pub(crate) fn open(&self, terminal: &str) {
        self.hub.open(self.id, terminal);
    }

    /// The phone closes `terminal`.
    pub(crate) fn close(&self, terminal: &str) {
        self.hub.close(self.id, terminal);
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

    /// A phone that connects with an id already connected takes it over, with nothing open.
    pub(crate) fn connect_as(self: &Arc<Self>, id: u32) -> Link {
        let (tx, frames) = mpsc::channel(PENDING);
        let mut state = self.state.lock();
        state.connected.insert(id, tx.clone());
        state.watched.retain(|_, watched| {
            watched.phones.remove(&id);
            !watched.phones.is_empty()
        });
        Link {
            hub: Arc::clone(self),
            id,
            sender: tx,
            frames,
        }
    }

    #[cfg(test)]
    pub(crate) fn connect(self: &Arc<Self>) -> Link {
        let id = {
            let mut state = self.state.lock();
            state.next += 1;
            state.next
        };
        self.connect_as(id)
    }

    /// The phone opens `terminal`; the first phone to do so subscribes to its output. False when
    /// the phone is not connected or the Terminal has no output to give.
    pub(crate) fn open(&self, phone: u32, terminal: &str) -> bool {
        let mut state = self.state.lock();
        if !state.connected.contains_key(&phone) {
            return false;
        }
        if let Some(watched) = state.watched.get_mut(terminal) {
            watched.phones.insert(phone);
            return true;
        }
        let hub = self.me.clone();
        let name = terminal.to_owned();
        let out: Out = Arc::new(move |bytes| {
            if let Some(hub) = hub.upgrade() {
                hub.output(&name, bytes);
            }
        });
        let Some(subscription) = self.source.open(terminal, out) else {
            return false;
        };
        state.watched.insert(
            terminal.to_owned(),
            Watched {
                _subscription: subscription,
                phones: HashSet::from([phone]),
            },
        );
        true
    }

    /// The phone closes `terminal`; the last one to do so releases the subscription.
    pub(crate) fn close(&self, phone: u32, terminal: &str) {
        let mut state = self.state.lock();
        if let Some(watched) = state.watched.get_mut(terminal) {
            watched.phones.remove(&phone);
            if watched.phones.is_empty() {
                state.watched.remove(terminal);
            }
        }
    }

    /// PH8: tells one phone that the Mac ended its view, when it is connected.
    pub(crate) fn tell_ended(&self, phone: u32, message: &str) {
        let state = self.state.lock();
        if let Some(tx) = state.connected.get(&phone) {
            let _ = tx.try_send(self.encoder.ended(message).into());
        }
    }

    /// Whether any phone is connected.
    pub(crate) fn has_phones(&self) -> bool {
        !self.state.lock().connected.is_empty()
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
