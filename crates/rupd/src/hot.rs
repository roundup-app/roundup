//! HD8493d: a Daemon that stays hot writes one stack sample of its threads to its data folder,
//! to be symbolized later with the symbol file `just promote` keeps for its build.

use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const HOT_PERCENT: f64 = 30.0;
const HOT_WINDOW: Duration = Duration::from_secs(60);
const COOLDOWN: Duration = Duration::from_secs(30 * 60);
const READ_EVERY: Duration = Duration::from_secs(5);
const SAMPLE_FOR: Duration = Duration::from_secs(3);

/// What the readings so far say: since when the CPU has stayed above the threshold, and when the
/// last sample was taken.
#[derive(Default)]
pub(crate) struct Heat {
    hot_since: Option<Instant>,
    last_sample: Option<Instant>,
}

impl Heat {
    /// Feed one reading; true when a sample is due now. A due sample starts the cool-down.
    pub(crate) fn observe(&mut self, now: Instant, cpu_percent: f64) -> bool {
        if cpu_percent <= HOT_PERCENT {
            self.hot_since = None;
            return false;
        }
        let since = *self.hot_since.get_or_insert(now);
        let cooled = self
            .last_sample
            .is_none_or(|last| now.duration_since(last) >= COOLDOWN);
        let due = now.duration_since(since) >= HOT_WINDOW && cooled;
        if due {
            self.last_sample = Some(now);
        }
        due
    }
}

/// One reading, one decision, at most one file. A capture that fails writes none.
pub(crate) fn tick(
    heat: &mut Heat,
    now: Instant,
    cpu_percent: f64,
    dir: &Path,
    stamp: u64,
    capture: impl FnOnce() -> io::Result<String>,
) -> Option<PathBuf> {
    if !heat.observe(now, cpu_percent) {
        return None;
    }
    let path = dir.join(format!("hot-sample-{stamp}.txt"));
    match capture().and_then(|text| std::fs::write(&path, text)) {
        Ok(()) => {
            eprintln!(
                "rupd: cpu above {HOT_PERCENT}% for {HOT_WINDOW:?}; stack sample in {}",
                path.display()
            );
            Some(path)
        }
        Err(err) => {
            eprintln!(
                "rupd: cpu above {HOT_PERCENT}% for {HOT_WINDOW:?}; stack sample failed: {err}"
            );
            None
        }
    }
}

/// The build UUID and load address of the running executable: the first image dyld or the loader lists.
pub(crate) fn running_image() -> (String, usize) {
    use findshlibs::{SharedLibrary, SharedLibraryId, TargetSharedLibrary};
    let mut image = ("unknown".to_owned(), 0);
    let mut first = true;
    TargetSharedLibrary::each(|lib| {
        if std::mem::take(&mut first) {
            let id = match lib.id() {
                Some(SharedLibraryId::Uuid(bytes)) => uuid_text(&bytes),
                Some(SharedLibraryId::GnuBuildId(bytes)) => {
                    bytes.iter().map(|b| format!("{b:02X}")).collect()
                }
                _ => "unknown".to_owned(),
            };
            image = (id, lib.actual_load_addr().0);
        }
    });
    image
}

/// The form `dwarfdump --uuid` prints.
fn uuid_text(bytes: &[u8; 16]) -> String {
    let hex: String = bytes.iter().map(|b| format!("{b:02X}")).collect();
    format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    )
}

/// The raw sample file: line one names the build, line two the load address, then one line per
/// distinct stack, `thread <name> <count> <address>...`, innermost frame first.
pub(crate) fn render(uuid: &str, load: usize, stacks: &[(String, isize, Vec<usize>)]) -> String {
    let mut text = format!("uuid {uuid}\nload 0x{load:x}\n");
    for (thread, count, frames) in stacks {
        text.push_str(&format!("thread {thread} {count}"));
        for ip in frames {
            text.push_str(&format!(" 0x{ip:x}"));
        }
        text.push('\n');
    }
    text
}

/// Sample the process's on-CPU threads for `SAMPLE_FOR`, addresses only: nothing is resolved here.
fn capture_stacks() -> io::Result<String> {
    let guard = pprof::ProfilerGuardBuilder::default()
        .frequency(100)
        .build()
        .map_err(io::Error::other)?;
    std::thread::sleep(SAMPLE_FOR);
    let report = guard
        .report()
        .build_unresolved()
        .map_err(io::Error::other)?;
    let stacks: Vec<_> = report
        .data
        .iter()
        .map(|(frames, count)| {
            let name = String::from_utf8_lossy(
                frames
                    .thread_name
                    .get(..frames.thread_name_length)
                    .unwrap_or_default(),
            )
            .replace(' ', "_");
            (
                name,
                *count,
                frames
                    .frames
                    .iter()
                    .map(|frame| frame.ip() as usize)
                    .collect(),
            )
        })
        .collect();
    let (uuid, load) = running_image();
    Ok(render(&uuid, load, &stacks))
}

/// CPU seconds this process has used.
fn cpu_seconds() -> f64 {
    let used = rustix::time::clock_gettime(rustix::time::ClockId::ProcessCPUTime);
    used.tv_sec as f64 + used.tv_nsec as f64 / 1e9
}

/// Read the process's CPU every `READ_EVERY` and write a sample when `Heat` says so.
pub(crate) async fn watch(dir: PathBuf) {
    let mut heat = Heat::default();
    let mut timer = tokio::time::interval(READ_EVERY);
    timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let (mut at, mut used) = (Instant::now(), cpu_seconds());
    loop {
        timer.tick().await;
        let (now, cpu) = (Instant::now(), cpu_seconds());
        let percent = (cpu - used) / now.duration_since(at).as_secs_f64().max(f64::EPSILON) * 100.0;
        (at, used) = (now, cpu);
        if percent <= HOT_PERCENT {
            heat.observe(now, percent);
            continue;
        }
        let stamp = u64::try_from(time::OffsetDateTime::now_utc().unix_timestamp()).unwrap_or(0);
        let owned = std::mem::take(&mut heat);
        let dir = dir.clone();
        // The capture waits out its sampling window, so it leaves the runtime's threads alone.
        let Ok(returned) = tokio::task::spawn_blocking(move || {
            let mut heat = owned;
            tick(&mut heat, now, percent, &dir, stamp, capture_stacks);
            heat
        })
        .await
        else {
            return;
        };
        heat = returned;
    }
}
