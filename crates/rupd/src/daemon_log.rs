//! The Daemon's log: one `log` facade, a size-capped `rupd.log` (S8888a), repeats of one cause
//! collapsed into a count (S8888c). Lines name Agents and Projects by id, never by prompt, name
//! or path (S8888d).

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use log::{Level, Log, Metadata, Record};
use parking_lot::Mutex;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

pub const LOG_FILE: &str = "rupd";
pub const MAX_BYTES: u64 = 1_000_000;

struct Repeat {
    site: (Option<String>, Option<u32>, String),
    level: Level,
    target: String,
    skipped: u64,
}

/// The facade's logger: `KeepOne` writes and rotates the file, this wrapper collapses repeats.
pub struct DaemonLog {
    file: Mutex<KeepOne>,
    last: Mutex<Option<Repeat>>,
}

/// The `RotationStrategy::KeepOne` of `crates/desktop/src/diagnostics.rs`: past the cap the file
/// becomes `<name>.1.log` and a new one starts.
struct KeepOne {
    path: PathBuf,
    file: File,
    len: u64,
}

impl KeepOne {
    fn open(path: PathBuf) -> io::Result<Self> {
        let file = OpenOptions::new().create(true).append(true).open(&path)?;
        let len = file.metadata()?.len();
        Ok(Self { path, file, len })
    }

    fn rotate(&mut self) -> io::Result<()> {
        self.file.flush()?;
        fs::rename(&self.path, self.path.with_extension("1.log"))?;
        *self = Self::open(self.path.clone())?;
        Ok(())
    }
}

impl Write for KeepOne {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.len > 0 && self.len + buf.len() as u64 > MAX_BYTES {
            self.rotate()?;
        }
        let n = self.file.write(buf)?;
        self.len += n as u64;
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

/// Open `rupd.log` in `dir`; past [`MAX_BYTES`] it rotates and keeps one earlier file.
pub fn open(dir: &Path) -> io::Result<DaemonLog> {
    fs::create_dir_all(dir)?;
    Ok(DaemonLog {
        file: Mutex::new(KeepOne::open(dir.join(format!("{LOG_FILE}.log")))?),
        last: Mutex::new(None),
    })
}

/// Install the Daemon's log as the process's `log` facade.
pub fn init(dir: &Path) -> io::Result<()> {
    log::set_boxed_logger(Box::new(open(dir)?)).map_err(io::Error::other)?;
    log::set_max_level(log::LevelFilter::Info);
    Ok(())
}

impl DaemonLog {
    fn write(&self, level: Level, target: &str, message: std::fmt::Arguments<'_>) {
        let at = OffsetDateTime::now_utc()
            .format(&Rfc3339)
            .unwrap_or_default();
        // A log that cannot be written has nowhere to report itself.
        let _ = writeln!(self.file.lock(), "{at} {level} {target} {message}");
    }

    fn summarize(&self, repeat: &Repeat) {
        if repeat.skipped > 0 {
            self.write(
                repeat.level,
                &repeat.target,
                format_args!("the line above repeated {} more times", repeat.skipped),
            );
        }
    }
}

impl Log for DaemonLog {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        metadata.level() <= Level::Info
    }

    fn log(&self, record: &Record<'_>) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let site = (
            record.file().map(str::to_owned),
            record.line(),
            record.args().to_string(),
        );
        let mut last = self.last.lock();
        if let Some(repeat) = last.as_mut()
            && repeat.site == site
        {
            repeat.skipped += 1;
            return;
        }
        if let Some(repeat) = last.take() {
            self.summarize(&repeat);
        }
        self.write(record.level(), record.target(), *record.args());
        *last = Some(Repeat {
            site,
            level: record.level(),
            target: record.target().to_owned(),
            skipped: 0,
        });
    }

    /// A repeat's summary is written when another line arrives or the log is flushed.
    fn flush(&self) {
        if let Some(repeat) = self.last.lock().take() {
            self.summarize(&repeat);
        }
        let _ = self.file.lock().flush();
    }
}
