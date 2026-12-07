//! X14: the Terminal output a connection selected with `terminal.output`.
//!
//! Each selection has its own task and its own bounded path to the socket writer, so a connection
//! that reads slowly sees a gap in that Terminal's bytes and slows nothing else. A connection that
//! asked for `binary` gets each byte chunk as one frame of header and the chunk the Terminal holds
//! (TF8931a); every other connection keeps the JSON notification.

use parking_lot::Mutex;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde::Serialize;

use crate::connection::Frame;
use terminal::{Output, OutputStream};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

/// Output frames waiting for the socket writer; past this a Terminal's stream is told it lagged.
pub(crate) const PENDING_FRAMES: usize = 64;

/// A connection's output selections and the bounded path they write through.
#[derive(Clone)]
pub(crate) struct Port {
    frames: mpsc::Sender<Frame>,
    selected: Arc<Selected>,
}

#[derive(Default)]
struct Selected {
    tasks: Mutex<HashMap<String, JoinHandle<()>>>,
    /// The next handle a binary selection of this connection takes; a frame carries it, never the
    /// Terminal's string id.
    next_handle: AtomicU32,
}

impl Drop for Selected {
    fn drop(&mut self) {
        for task in self.tasks.get_mut().values() {
            task.abort();
        }
    }
}

impl Port {
    pub(crate) fn new() -> (Self, mpsc::Receiver<Frame>) {
        let (frames, pending) = mpsc::channel(PENDING_FRAMES);
        (
            Self {
                frames,
                selected: Arc::default(),
            },
            pending,
        )
    }

    /// Deliver `stream` as this connection's selection of Terminal `id`, replacing an earlier one.
    /// With `binary`, bytes go as frames and the answer is the handle they carry.
    pub(crate) fn select(&self, id: &str, stream: OutputStream, binary: bool) -> Option<u32> {
        self.select_with(id, Stream::Terminal(stream), binary)
    }

    fn select_with(&self, id: &str, stream: Stream, binary: bool) -> Option<u32> {
        let handle = binary.then(|| self.selected.next_handle.fetch_add(1, Ordering::Relaxed));
        let task = tokio::spawn(forward(id.to_owned(), handle, stream, self.frames.clone()));
        let earlier = self.selected.tasks.lock().insert(id.to_owned(), task);
        if let Some(earlier) = earlier {
            earlier.abort();
        }
        handle
    }

    /// Release the selection of Terminal `id`; none selected is not an error.
    pub(crate) fn release(&self, id: &str) {
        if let Some(task) = self.selected.tasks.lock().remove(id) {
            task.abort();
        }
    }
}

// The in-memory variant observes forwarding/cancellation without starting a PTY.
enum Stream {
    Terminal(OutputStream),
    #[cfg(any(test, feature = "test-support"))]
    Memory(mpsc::Receiver<Output>),
}
impl Stream {
    async fn next(&mut self) -> Option<Output> {
        match self {
            Self::Terminal(stream) => stream.next().await,
            #[cfg(any(test, feature = "test-support"))]
            Self::Memory(stream) => stream.recv().await,
        }
    }
}

async fn forward(id: String, handle: Option<u32>, mut stream: Stream, frames: mpsc::Sender<Frame>) {
    loop {
        let item = tokio::select! {
            _ = frames.closed() => return,
            item = stream.next() => item,
        };
        let Some(item) = item else { return };
        let frame = match (handle, &item) {
            (Some(handle), Output::Bytes { offset, bytes }) => Frame::Output(
                rpc::output_frame::head(handle, *offset, bytes.len()),
                Arc::clone(bytes),
            ),
            _ => match frame(&id, &item) {
                Ok(frame) => frame,
                Err(_) => return,
            },
        };
        if frames.send(frame).await.is_err() {
            return;
        }
    }
}

/// TF8931d, TF8931e: serves in-memory Terminal output on `socket` as a connection that selected each
/// Terminal with `binary` is served; the Terminals take the handles 0, 1, … in order. Ends once
/// every stream ended and every frame is written.
#[cfg(any(test, feature = "test-support"))]
pub(crate) async fn serve_memory(
    socket: tokio::net::UnixStream,
    outputs: Vec<(String, mpsc::Receiver<Output>)>,
) -> std::io::Result<()> {
    let (_read, write) = socket.into_split();
    let (port, pending) = Port::new();
    let (outbox, inbox) = mpsc::unbounded_channel();
    let (finished, finish) = tokio::sync::oneshot::channel();
    let writer = tokio::spawn(crate::connection::write_frames(
        write, inbox, pending, finish,
    ));
    for (id, stream) in outputs {
        port.select_with(&id, Stream::Memory(stream), true);
    }
    let selected: Vec<_> = port
        .selected
        .tasks
        .lock()
        .drain()
        .map(|(_, task)| task)
        .collect();
    for task in selected {
        task.await.map_err(std::io::Error::other)?;
    }
    while port.frames.capacity() < PENDING_FRAMES {
        tokio::task::yield_now().await;
    }
    drop(outbox);
    let _ = finished.send(());
    writer.await.map_err(std::io::Error::other)?
}

fn frame(id: &str, item: &Output) -> serde_json::Result<Frame> {
    #[derive(Serialize)]
    struct Envelope<T> {
        jsonrpc: &'static str,
        method: &'static str,
        params: T,
    }
    #[derive(Serialize)]
    struct Bytes<'a> {
        id: &'a str,
        offset: u64,
        data: &'a str,
    }
    #[derive(Serialize)]
    struct Gap<'a> {
        id: &'a str,
        from: u64,
        to: u64,
    }
    let text = match item {
        Output::Bytes { offset, bytes } => serde_json::to_string(&Envelope {
            jsonrpc: "2.0",
            method: "terminal.output",
            params: Bytes {
                id,
                offset: *offset,
                data: &STANDARD.encode(bytes),
            },
        }),
        Output::Gap { from, to } => serde_json::to_string(&Envelope {
            jsonrpc: "2.0",
            method: "terminal.gap",
            params: Gap {
                id,
                from: *from,
                to: *to,
            },
        }),
    };
    text.map(Frame::Json)
}

#[cfg(test)]
mod tests {
    use super::*;
    use contracts::terminal::{OutputEvent, OutputGap};
    use serde_json::{Value, json};
    use std::future::Future;
    use tokio::io::{AsyncBufReadExt, BufReader};

    fn fixture() -> (String, Output) {
        let mut bytes: Vec<u8> = (0..8192).map(|n| n as u8).collect();
        bytes[0] = 0xa9;
        bytes[8191] = 0xc3;
        (
            "终端\"\\\n\t\0".into(),
            Output::Bytes {
                offset: 71,
                bytes: bytes.into(),
            },
        )
    }

    fn old_frame(id: &str, item: &Output) -> Frame {
        match item {
            Output::Bytes { offset, bytes } => json!({
                "jsonrpc": "2.0", "method": "terminal.output",
                "params": OutputEvent { id: id.to_owned(), offset: *offset, data: STANDARD.encode(bytes) },
            }),
            Output::Gap { from, to } => json!({
                "jsonrpc": "2.0", "method": "terminal.gap",
                "params": OutputGap { id: id.to_owned(), from: *from, to: *to },
            }),
        }.into()
    }

    fn line_value(line: &[u8]) -> Value {
        assert_eq!(line.last(), Some(&b'\n'));
        assert_eq!(line.iter().filter(|&&b| b == b'\n').count(), 1);
        serde_json::from_slice(line).unwrap()
    }

    #[test]
    fn r5638a_output_line_preserves_bytes_and_metadata() {
        let (id, item) = fixture();
        let value = line_value(&frame(&id, &item).unwrap().into_line().unwrap());
        assert_eq!(value, old_frame(&id, &item).into_value().unwrap());
        let Output::Bytes { bytes, .. } = item else {
            unreachable!()
        };
        assert_eq!(
            STANDARD
                .decode(value["params"]["data"].as_str().unwrap())
                .unwrap(),
            &*bytes
        );
        assert!(value.get("id").is_none());
    }

    #[test]
    fn r5638a_gap_line_preserves_range() {
        let (id, _) = fixture();
        let gap = Output::Gap {
            from: (1 << 54) + 1,
            to: u64::MAX,
        };
        assert_eq!(
            line_value(&frame(&id, &gap).unwrap().into_line().unwrap()),
            old_frame(&id, &gap).into_value().unwrap()
        );
    }

    #[test]
    fn r5638b_output_framing_allocates_less_than_value_envelope() {
        let (id, item) = fixture();
        let (mut old, mut new) = (None, None);
        let before =
            allocation_counter::measure(|| old = Some(old_frame(&id, &item).into_line().unwrap()));
        let after = allocation_counter::measure(|| {
            new = Some(frame(&id, &item).unwrap().into_line().unwrap())
        });
        assert_eq!(
            line_value(old.as_ref().unwrap()),
            line_value(new.as_ref().unwrap())
        );
        log::warn!(
            "8 KiB output allocated bytes: old={} new={}",
            before.bytes_total,
            after.bytes_total
        );
        assert!(after.bytes_total < before.bytes_total);
    }

    #[tokio::test]
    async fn r5638f_gap_and_final_tail_survive_framing() {
        let (port, mut pending) = Port::new();
        let (tx, rx) = mpsc::channel(2);
        tx.send(Output::Gap { from: 7, to: 19 }).await.unwrap();
        tx.send(Output::Bytes {
            offset: 19,
            bytes: Arc::from(&b"tail\xc3"[..]),
        })
        .await
        .unwrap();
        drop(tx);
        port.select_with("one", Stream::Memory(rx), false);
        let gap = pending.recv().await.unwrap().into_value().unwrap();
        let tail = pending.recv().await.unwrap().into_value().unwrap();
        assert_eq!(
            gap,
            json!({"jsonrpc":"2.0","method":"terminal.gap","params":{"id":"one","from":7,"to":19}})
        );
        assert_eq!(tail["params"]["offset"], 19);
        assert_eq!(
            STANDARD
                .decode(tail["params"]["data"].as_str().unwrap())
                .unwrap(),
            b"tail\xc3"
        );
        let task = port.selected.tasks.lock().remove("one").unwrap();
        task.await.unwrap();
    }

    #[tokio::test]
    async fn r5638f_selection_cancellation_releases_only_its_stream() {
        let (port, mut pending) = Port::new();
        let (old, rx) = mpsc::channel(1);
        port.select_with("one", Stream::Memory(rx), false);
        let (new, rx) = mpsc::channel(1);
        port.select_with("one", Stream::Memory(rx), false);
        old.closed().await;
        let (other, rx) = mpsc::channel(1);
        port.select_with("two", Stream::Memory(rx), false);
        port.release("one");
        new.closed().await;
        assert!(!other.is_closed());
        other.send(Output::Gap { from: 3, to: 9 }).await.unwrap();
        assert_eq!(
            pending.recv().await.unwrap().into_value().unwrap()["params"]["id"],
            "two"
        );
        assert!(pending.try_recv().is_err());
        drop(port);
        other.closed().await;
        assert!(pending.recv().await.is_none());
    }

    #[tokio::test]
    async fn r5638f_reply_precedes_queued_output() {
        let (tx, rx) = mpsc::unbounded_channel();
        let (port, pending) = Port::new();
        let output = &port.frames;
        for n in 0..64 {
            output.try_send(json!({"output": n}).into()).unwrap();
        }
        assert!(matches!(
            output.try_send(json!({}).into()),
            Err(mpsc::error::TrySendError::Full(_))
        ));
        tx.send(json!({"id":7,"result":null}).into()).unwrap();
        let (_done, finish) = tokio::sync::oneshot::channel();
        let (writer, reader) = tokio::io::duplex(65536);
        let task = tokio::spawn(crate::connection::write_frames(writer, rx, pending, finish));
        let mut lines = BufReader::new(reader).lines();
        let first: Value =
            serde_json::from_str(&lines.next_line().await.unwrap().unwrap()).unwrap();
        assert_eq!(first, json!({"id":7,"result":null}));
        for n in 0..64 {
            let value: Value =
                serde_json::from_str(&lines.next_line().await.unwrap().unwrap()).unwrap();
            assert_eq!(value, json!({"output":n}));
        }
        drop(tx);
        task.await.unwrap().unwrap();
    }

    fn bytes_of(offset: u64, bytes: &[u8]) -> Output {
        Output::Bytes {
            offset,
            bytes: Arc::from(bytes),
        }
    }

    #[tokio::test]
    async fn tf8931a_json_notifications_carry_no_output_bytes() {
        let (id, item) = fixture();
        let Output::Bytes { offset, bytes } = &item else {
            unreachable!()
        };
        let (port, mut pending) = Port::new();
        let (tx, rx) = mpsc::channel(3);
        tx.send(item.clone()).await.unwrap();
        tx.send(Output::Gap { from: 7, to: 19 }).await.unwrap();
        drop(tx);
        assert_eq!(port.select_with(&id, Stream::Memory(rx), true), Some(0));
        let Some(Frame::Output(head, body)) = pending.recv().await else {
            panic!("a binary selection gets its bytes as a frame")
        };
        assert_eq!(head, rpc::output_frame::head(0, *offset, bytes.len()));
        assert_eq!(&*body, &**bytes);
        let gap = pending.recv().await.unwrap().into_value().unwrap();
        assert_eq!(gap["method"], "terminal.gap");
        assert_eq!(gap["params"]["id"], id.as_str());
        assert!(pending.try_recv().is_err());

        let (tx, rx) = mpsc::channel(1);
        tx.send(item).await.unwrap();
        assert_eq!(port.select_with("json", Stream::Memory(rx), false), None);
        let line = pending.recv().await.unwrap().into_value().unwrap();
        assert_eq!(line["method"], "terminal.output");
    }

    #[test]
    fn tf8931b_daemon_forward_allocates_at_most_once_per_chunk() {
        let bytes = vec![0x5a_u8; 8192];
        let (tx, rx) = mpsc::channel(1);
        tx.try_send(bytes_of(0, &bytes)).unwrap();
        let (frames, mut pending) = mpsc::channel(PENDING_FRAMES);
        let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
        let mut task = std::pin::pin!(forward("t".into(), Some(1), Stream::Memory(rx), frames));
        let forwarded = allocation_counter::measure(|| {
            assert!(task.as_mut().poll(&mut cx).is_pending());
        });
        let frame = pending.try_recv().unwrap();
        let mut written = Vec::with_capacity(8192 + rpc::output_frame::HEAD);
        let wrote = {
            let mut write = std::pin::pin!(crate::connection::write_frame(&mut written, frame));
            allocation_counter::measure(|| {
                assert!(write.as_mut().poll(&mut cx).is_ready());
            })
        };
        assert!(forwarded.count_total + wrote.count_total <= 1);
        assert_eq!(written.len(), rpc::output_frame::HEAD + 8192);
        assert!(written.len() <= 2 * 8192);
        assert_eq!(&written[rpc::output_frame::HEAD..], &bytes[..]);
    }

    #[tokio::test]
    async fn tf8931d_flood_does_not_starve_another_terminal() {
        const FLOOD: u64 = 512;
        let (flood_tx, flood_rx) = mpsc::channel(8);
        let (echo_tx, echo_rx) = mpsc::channel(1);
        let (server, client) = tokio::net::UnixStream::pair().unwrap();
        let served = tokio::spawn(serve_memory(
            server,
            vec![("flood".into(), flood_rx), ("echo".into(), echo_rx)],
        ));
        let chunk = vec![0xa5_u8; 8192];
        tokio::spawn(async move {
            for n in 0..FLOOD {
                if n == 100 {
                    echo_tx.send(bytes_of(0, b"x")).await.unwrap();
                }
                flood_tx.send(bytes_of(n * 8192, &chunk)).await.unwrap();
            }
        });
        let mut client = rpc::Client::from_stream(client);
        let mut frames = client.take_binary_output().unwrap();
        let (mut seen, mut echo_at, mut next) = (0, None, 0);
        while let Some(rpc::BinaryFrame::Bytes(got)) = frames.recv().await {
            if got.handle == 1 {
                echo_at = Some(seen);
            } else {
                assert_eq!(got.offset, next, "the flood's bytes stay in order");
                next += got.bytes.len() as u64;
            }
            seen += 1;
        }
        served.await.unwrap().unwrap();
        assert_eq!(next, FLOOD * 8192);
        assert!(
            echo_at.unwrap() < seen - 1,
            "the echo arrived before the flood's last frame"
        );
    }

    #[tokio::test]
    async fn tl8932a_the_daemon_keeps_no_second_log() {
        use contracts::terminal::{CatchUp, CatchUpParams};

        // `Port` is its sender and its selections: no byte buffer to hold a second log.
        let Port {
            frames: _,
            selected,
        } = Port::new().0;
        let Selected {
            tasks: _,
            next_handle: _,
        } = &*selected;

        const LOG_BYTES: usize = 1_048_576;
        let dir = tempfile::tempdir().unwrap();
        let terminals = terminal::Terminals::open(dir.path(), rpc::Bus::new()).unwrap();
        let id = terminals.open_read_only("8932", 80, 24).unwrap();
        let mut seed = 0x8932_u64;
        let input: Vec<u8> = (0..3 << 20)
            .map(|_| {
                seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
                (seed >> 56) as u8
            })
            .collect();
        for chunk in input.chunks(8192) {
            terminals.append(&id, chunk).unwrap();
        }
        let incarnation = terminals.list().await.remove(0).incarnation;
        let oldest = (input.len() - LOG_BYTES) as u64;
        let reply = |after| {
            terminals.catch_up(&CatchUpParams {
                id: id.clone(),
                incarnation: incarnation.clone(),
                after,
            })
        };
        let CatchUp::Contiguous { data, after, .. } = reply(oldest).unwrap() else {
            panic!("the oldest retained offset is a gap")
        };
        assert_eq!(after, input.len() as u64);
        assert_eq!(
            STANDARD.decode(data).unwrap(),
            input[input.len() - LOG_BYTES..]
        );
        assert!(matches!(reply(oldest - 1).unwrap(), CatchUp::Gap { from, .. } if from == oldest));
    }
}
