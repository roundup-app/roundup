//! TF8931a: a Terminal's bytes as one binary frame on the Daemon's socket.
//!
//! A frame is `MARK`, a big-endian `u32` length of everything after it, a `u32` Terminal handle, a
//! `u64` offset and the bytes. A JSON line never starts with `MARK`, so a reader tells the two apart
//! by the first byte.

use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncReadExt};

/// The first byte of a binary frame.
pub const MARK: u8 = 0;
/// Bytes before the payload: `MARK`, the length, the handle and the offset.
pub const HEAD: usize = 17;
/// The longest payload read; a longer length is a corrupt or hostile stream.
pub const MAX_BYTES: usize = 16 << 20;

/// The header of a frame carrying `len` bytes of Terminal `handle` from `offset`.
pub fn head(handle: u32, offset: u64, len: usize) -> [u8; HEAD] {
    let mut head = [MARK; HEAD];
    head[1..5].copy_from_slice(&((len + 12) as u32).to_be_bytes());
    head[5..9].copy_from_slice(&handle.to_be_bytes());
    head[9..].copy_from_slice(&offset.to_be_bytes());
    head
}

/// A Terminal's bytes as the client reads them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chunk {
    pub handle: u32,
    pub offset: u64,
    pub bytes: Vec<u8>,
}

/// What the next thing on the socket was.
pub(crate) enum Incoming {
    Closed,
    /// A JSON line, now in the caller's `line` buffer.
    Line,
    Output(Chunk),
}

/// Reads the next line into `line` (cleared first, capacity kept) or the next binary frame, whose
/// bytes are read straight into one new buffer.
pub(crate) async fn read<R: AsyncBufRead + Unpin>(
    reader: &mut R,
    line: &mut Vec<u8>,
) -> std::io::Result<Incoming> {
    match reader.fill_buf().await?.first() {
        None => Ok(Incoming::Closed),
        Some(&MARK) => {
            reader.consume(1);
            let mut head = [0u8; HEAD - 1];
            reader.read_exact(&mut head).await?;
            let [l0, l1, l2, l3, h0, h1, h2, h3, rest @ ..] = head;
            let len = u32::from_be_bytes([l0, l1, l2, l3]) as usize;
            let Some(len) = len.checked_sub(12).filter(|len| *len <= MAX_BYTES) else {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "an output frame has a length that is not 12 to 12 + 16 MiB",
                ));
            };
            let mut bytes = Vec::with_capacity(len);
            let mut body = (&mut *reader).take(len as u64);
            while bytes.len() < len {
                if body.read_buf(&mut bytes).await? == 0 {
                    return Err(std::io::ErrorKind::UnexpectedEof.into());
                }
            }
            Ok(Incoming::Output(Chunk {
                handle: u32::from_be_bytes([h0, h1, h2, h3]),
                offset: u64::from_be_bytes(rest),
                bytes,
            }))
        }
        Some(_) => {
            line.clear();
            reader.read_until(b'\n', line).await?;
            Ok(Incoming::Line)
        }
    }
}

