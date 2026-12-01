//! What the Daemon gives the phone server: its Terminals' output, and its Status events.

use std::sync::Arc;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use contracts::EventData;
use rpc::Bus;
use serde_json::json;
use terminal::{Output, Terminals};

use super::hub::{Encode, Hub, Out, Source};
use super::{Aborting, Feed};

/// Server-sent events, which a phone's page reads with the platform's `EventSource`.
pub(super) struct Frames;

impl Encode for Frames {
    fn list(&self, change: &serde_json::Value) -> Vec<u8> {
        format!("event: list\ndata: {change}\n\n").into_bytes()
    }

    fn output(&self, terminal: &str, bytes: &[u8]) -> Vec<u8> {
        let data = json!({"id": terminal, "data": STANDARD.encode(bytes)});
        format!("event: output\ndata: {data}\n\n").into_bytes()
    }
}

pub(super) struct Output14(pub(super) Arc<Terminals>);

impl Source for Output14 {
    fn open(&self, terminal: &str, out: Out) -> Option<Box<dyn Send>> {
        let mut stream = self.0.subscribe_output(terminal).ok()?;
        Some(Box::new(Aborting(tokio::spawn(async move {
            while let Some(output) = stream.next().await {
                if let Output::Bytes { bytes, .. } = output {
                    out(&bytes);
                }
            }
        }))))
    }
}

/// An Agent's Status, told to the phones connected while the server is on.
pub(super) fn status_feed(bus: Bus) -> Feed {
    Arc::new(move |hub: Arc<Hub>| {
        let mut events = bus.subscribe();
        Aborting(tokio::spawn(async move {
            while let Ok(event) = events.recv().await {
                if let EventData::AgentStatus(status) = event.data {
                    hub.list_changed(&json!({"id": status.id, "status": status.status}));
                }
            }
        }))
    })
}
