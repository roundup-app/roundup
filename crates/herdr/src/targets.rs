//! MC77: the ssh target each Machine was added with. The pinned core lists a Machine under its
//! target's bare host and gives no target back, so roundup keeps the pair it added and dials it.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Mutex;

static KEPT: Mutex<(Option<PathBuf>, BTreeMap<String, String>)> =
    Mutex::new((None, BTreeMap::new()));

/// Keeps the pairs in `file` from now on, and loads those it holds.
pub fn keep_in(file: PathBuf) {
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(saved) = std::fs::read(&file)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<BTreeMap<String, String>>(&bytes).ok())
    {
        kept.1.extend(saved);
    }
    kept.0 = Some(file);
}

/// `name` is listed for the Machine added with `target`; a Machine listed under its own target
/// needs no pair.
pub fn record(name: &str, target: &str) {
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    if name == target || kept.1.get(name).is_some_and(|t| t == target) {
        return;
    }
    kept.1.insert(name.to_owned(), target.to_owned());
    if let (Some(file), Ok(bytes)) = (&kept.0, serde_json::to_vec(&kept.1)) {
        let tmp = file.with_extension("tmp");
        if std::fs::write(&tmp, bytes).is_ok() {
            let _ = std::fs::rename(&tmp, file);
        }
    }
}

/// The host ssh dials for the listed Machine `name`: its target, else the name itself.
pub fn resolve(name: &str) -> String {
    let kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    kept.1.get(name).cloned().unwrap_or_else(|| name.to_owned())
}
