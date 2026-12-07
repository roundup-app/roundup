//! The Models a vendor's CLI lists, read once per process in the background: an Adapter's
//! `models()` never waits on the vendor, and offers its built-in list until the read ends.

use std::ffi::OsString;
use std::io::Read;
use std::process::{Command, Stdio};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

/// How long the vendor's `models` command may run before it is killed.
const BOUND: Duration = Duration::from_secs(2);

type Models = Vec<(String, String)>;

pub(crate) struct Listing {
    models: OnceLock<Option<Models>>,
    started: Mutex<bool>,
}

impl Listing {
    pub(crate) const fn new() -> Self {
        Self {
            models: OnceLock::new(),
            started: Mutex::new(false),
        }
    }

    /// The list the background read found, once it has ended and named something. The first
    /// call starts the read: `bin` names the program and
    /// `parse` turns its `models` output into the list, `None` when it names nothing.
    pub(crate) fn discovered(
        &'static self,
        bin: fn() -> OsString,
        parse: fn(&str) -> Option<Models>,
    ) -> Option<Models> {
        let mut started = self
            .started
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if !*started {
            *started = true;
            std::thread::spawn(move || {
                let _ = self.models.set(run(&bin(), parse));
            });
        }
        self.models.get().cloned().flatten()
    }
}

fn run(bin: &OsString, parse: fn(&str) -> Option<Models>) -> Option<Models> {
    let mut child = Command::new(bin)
        .arg("models")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut stdout = child.stdout.take()?;
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut text = String::new();
        let _ = stdout.read_to_string(&mut text);
        let _ = sender.send(text);
    });
    let text = receiver.recv_timeout(BOUND).ok();
    // A read past its bound, or one that failed, is killed and reaped here.
    let _ = child.kill();
    let _ = child.wait();
    text.and_then(|text| parse(&text))
}
