//! A per-Mac record one file holds for every Project's Daemon: each change is read, applied and
//! written under a lock, and each read is of the file as it is now.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::Path;

use fd_lock::RwLock;
use serde::Serialize;
use serde::de::DeserializeOwned;

/// What `path` holds; `T::default()` when it is absent or unreadable, which grants nothing.
pub(super) fn read<T: DeserializeOwned + Default>(path: &Path) -> T {
    std::fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

/// Applies `change` to what `path` holds now and writes the result whole, so no other Daemon's
/// write is lost and a reader never sees half a file. Nothing is written when `change` answers
/// `false`.
pub(super) fn update<T: DeserializeOwned + Default + Serialize>(
    path: &Path,
    change: impl FnOnce(&mut T) -> bool,
) -> std::io::Result<()> {
    let mut lock = RwLock::new(lock_file(path)?);
    let _locked = lock.write()?;
    let mut value: T = read(path);
    if !change(&mut value) {
        return Ok(());
    }
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    let mut temp = tempfile::NamedTempFile::new_in(dir)?;
    temp.write_all(&serde_json::to_vec(&value)?)?;
    temp.persist(path).map_err(|err| err.error)?;
    Ok(())
}

fn lock_file(path: &Path) -> std::io::Result<File> {
    let mut name = path.as_os_str().to_owned();
    name.push(".lock");
    OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(name)
}
