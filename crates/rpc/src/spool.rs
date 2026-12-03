//! MC20, MC21: the Spool, one fsynced line per hook report in `<dir>/spool`, written by `rup` and
//! read by whoever applies it: the Daemon's drain on this machine, or the relay for a Mac.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use rustix::fs::{FlockOperation, flock};
use serde_json::Value;

/// `$RUPQ_DIR`, else `~/.rupq`.
pub fn root() -> io::Result<PathBuf> {
    if let Some(dir) = std::env::var_os("RUPQ_DIR") {
        return Ok(dir.into());
    }
    std::env::var_os("HOME")
        .map(|home| PathBuf::from(home).join(".rupq"))
        .ok_or_else(|| io::Error::other("neither RUPQ_DIR nor HOME is set"))
}

/// One Spool line.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub id: String,
    pub line: String,
}

impl Entry {
    /// The Agent that sent it: `id` is `<agent>:<seq>`.
    pub fn agent(&self) -> &str {
        self.id.rsplit_once(':').map_or("", |(agent, _)| agent)
    }
}

/// The Spool's lock, kept until the returned file drops.
pub fn locked(root: &Path) -> io::Result<fs::File> {
    fs::create_dir_all(root)?;
    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(root.join("spool.lock"))?;
    flock(&lock, FlockOperation::LockExclusive)?;
    Ok(lock)
}

/// The Spool, in order.
pub fn pending(root: &Path) -> io::Result<Vec<Entry>> {
    let text = match fs::read_to_string(root.join("spool")) {
        Ok(text) => text,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(err) => return Err(err),
    };
    Ok(text
        .lines()
        .filter_map(|line| {
            let id = serde_json::from_str::<Value>(line)
                .ok()?
                .get("id")?
                .as_str()?
                .to_owned();
            Some(Entry {
                id,
                line: line.to_owned(),
            })
        })
        .collect())
}

/// MC23: delete the line of `id`, once whoever applies it has acked.
pub fn remove(root: &Path, id: &str) -> io::Result<()> {
    let _lock = locked(root)?;
    let kept: String = pending(root)?
        .into_iter()
        .filter(|entry| entry.id != id)
        .map(|entry| entry.line + "\n")
        .collect();
    let temp = root.join("spool.tmp");
    let mut file = fs::File::create(&temp)?;
    file.write_all(kept.as_bytes())?;
    file.sync_all()?;
    fs::rename(&temp, root.join("spool"))?;
    fs::File::open(root)?.sync_all()
}
