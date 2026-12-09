//! How roundup writes a submitted Steer and an Interrupt to a Claude Code Terminal.

/// How long the `\r` of a Steer waits behind its paste: Claude Code takes an `\r` that arrives
/// with the end of a paste as part of the paste and leaves the text unsubmitted.
const SUBMIT_PAUSE: std::time::Duration = std::time::Duration::from_millis(100);

/// Write `bytes` from `steer_bytes` or `verbatim_bytes`: everything up to the final `\r`, a
/// flush, `SUBMIT_PAUSE`, then the `\r` on its own. The Terminal's input thread runs this whole,
/// so no other write comes between the two.
pub fn write_submitted(
    writer: &mut dyn std::io::Write,
    bytes: &[u8],
    accepted: Option<&std::sync::Mutex<bool>>,
) -> std::io::Result<()> {
    let paste = bytes.strip_suffix(b"\r").ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "a Steer's bytes end with the submitting carriage return",
        )
    })?;
    writer.write_all(paste)?;
    writer.flush()?;
    std::thread::sleep(SUBMIT_PAUSE);
    // A hook can arrive before the input thread reports completion to its caller.
    // Only the final write holds this gate, so paste settling never blocks Signals.
    let poisoned = |_| std::io::Error::other("slash-command write gate poisoned");
    let mut accepted = accepted
        .map(|gate| gate.lock().map_err(poisoned))
        .transpose()?;
    writer.write_all(b"\r")?;
    writer.flush()?;
    if let Some(accepted) = &mut accepted {
        **accepted = true;
    }
    Ok(())
}

/// The bytes of an Interrupt (H13): one `ESC`, which ends Claude Code's turn.
pub fn interrupt_bytes() -> Vec<u8> {
    vec![0x1b]
}
