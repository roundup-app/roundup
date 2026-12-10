//! U5984h: the Terminal names Ghostty, marked roundup, with the version herdr-core itself answers.

use serde_json::{Value, json};

use super::Shared;

/// Put `TERM_PROGRAM=ghostty` and `TERM_PROGRAM_VERSION=<version> (roundup)` into a `terminal.run`
/// request for `machine` (`None` is this one). The version is read once from the core with a
/// throwaway program, so the Daemon keeps no second copy; when the core gives no `ghostty` reply
/// the program keeps the core's own plain identity.
pub(super) async fn mark(
    conn: &herdr::Conn,
    shared: &Shared,
    machine: Option<&str>,
    request: &mut Value,
) {
    let Some(version) = ghostty_version(conn, shared, machine.unwrap_or_default()).await else {
        return;
    };
    if let Some(env) = request.get_mut("env").and_then(Value::as_object_mut) {
        env.insert("TERM_PROGRAM".into(), json!("ghostty"));
        env.insert(
            "TERM_PROGRAM_VERSION".into(),
            json!(format!("{version} (roundup)")),
        );
    }
}

async fn ghostty_version(conn: &herdr::Conn, shared: &Shared, key: &str) -> Option<String> {
    if let Some(known) = shared.ghostty.lock().ok()?.get(key) {
        return known.clone();
    }
    // A tenth of a second of silence ends the read, since this runs before every first spawn (G2d: 300 ms).
    let argv = [
        "sh".to_owned(),
        "-c".into(),
        r"stty raw -echo min 0 time 1; printf '\033[>q'; cat".into(),
    ];
    let version = conn
        .exec(&argv, "/", std::time::Duration::from_secs(10))
        .await
        .ok()
        .and_then(|done| xtversion_reply(&done.stdout));
    shared
        .ghostty
        .lock()
        .ok()?
        .insert(key.to_owned(), version.clone());
    version
}

/// The version in a `DCS > | ghostty <version> ST` reply.
fn xtversion_reply(bytes: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(bytes);
    let after = text.split_once("\x1bP>|ghostty ")?.1;
    let version = after.split('\x1b').next()?.trim();
    (!version.is_empty()).then(|| version.to_owned())
}

/// A test core that never answers XTVERSION is not probed for `machine`.
#[cfg(test)]
pub(super) fn skip_probe(shared: &Shared, machine: &str) {
    shared
        .ghostty
        .lock()
        .unwrap()
        .insert(machine.to_owned(), None);
}
