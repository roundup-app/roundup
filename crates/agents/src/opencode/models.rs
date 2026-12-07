//! OA1: the Models this Adapter offers: what `opencode models` lists, else a built-in one.

/// `(id, label)`: the Engine's own identity.
pub(crate) fn engine() -> (&'static str, &'static str) {
    ("opencode", "OpenCode")
}

/// `(id, label)`: stands in until a read names others, and when none can be read.
const BUILTIN: [(&str, &str); 1] = [("opencode/big-pickle", "Big Pickle")];

/// OA1: the Models offered. Never reads the vendor on the caller's path: the first call starts
/// the one background read, and a call before it ends sees the built-in list.
pub(crate) fn models() -> Vec<(String, String)> {
    #[cfg(not(any(test, feature = "test-support")))]
    if let Some(read) = read::discovered() {
        return read;
    }
    builtin()
}

fn builtin() -> Vec<(String, String)> {
    BUILTIN
        .iter()
        .map(|&(id, label)| (id.to_owned(), label.to_owned()))
        .collect()
}

/// OA1: each `provider/model` line of `opencode models`' output, once; anything else (a banner,
/// a blank, a line with a space) is dropped. `None` when it names nothing, so the built-in list
/// stays in force.
#[cfg_attr(any(test, feature = "test-support"), allow(dead_code))]
pub(super) fn parse(output: &str) -> Option<Vec<(String, String)>> {
    let mut models: Vec<(String, String)> = Vec::new();
    for line in output.lines().map(str::trim) {
        let listed = line.split_once('/').is_some_and(|(provider, model)| {
            !provider.is_empty() && !model.is_empty() && !line.contains(char::is_whitespace)
        });
        if listed && !models.iter().any(|(id, _)| id == line) {
            models.push((line.to_owned(), line.to_owned()));
        }
    }
    (!models.is_empty()).then_some(models)
}

#[cfg(not(any(test, feature = "test-support")))]
mod read {
    use std::io::Read;
    use std::process::{Command, Stdio};
    use std::sync::{Mutex, OnceLock};
    use std::time::Duration;

    const BOUND: Duration = Duration::from_secs(2);

    static MODELS: OnceLock<Option<Vec<(String, String)>>> = OnceLock::new();
    static STARTED: Mutex<bool> = Mutex::new(false);

    /// The list the background read found, once it has ended and named something.
    pub(super) fn discovered() -> Option<Vec<(String, String)>> {
        let mut started = STARTED
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if !*started {
            *started = true;
            std::thread::spawn(|| {
                let _ = MODELS.set(run());
            });
        }
        MODELS.get().cloned().flatten()
    }

    fn run() -> Option<Vec<(String, String)>> {
        let mut child =
            rpc::busy::command(super::super::launch::bin(|name| std::env::var_os(name)))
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
        text.and_then(|text| super::parse(&text))
    }
}
