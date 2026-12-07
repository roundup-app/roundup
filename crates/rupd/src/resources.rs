//! D8: an Agent's Resource use, sampled inside `project.resources` and nowhere else. Memory and
//! CPU are read from the operating system's program table over the tree below the Agent's
//! program; disk is the size of the Agent's Worktree. Nothing here runs between calls, and
//! nothing is sent to an Agent.

use parking_lot::Mutex;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use contracts::project::AgentResources;

/// Two calls this close share one sample.
const SHARE: Duration = Duration::from_secs(1);
/// A Worktree's size is walked again no sooner than this.
const DISK_TTL: Duration = Duration::from_secs(30);
/// How long a call waits for the walks it started.
const WALK_WAIT: Duration = Duration::from_secs(1);
/// Clock ticks per second in `/proc/<pid>/stat`.
const TICKS: f64 = 100.0;

/// One program in the table.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Proc {
    pid: u32,
    ppid: u32,
    rss_bytes: u64,
    cpu_secs: f64,
}

/// The program table: `/proc` where there is one, else `ps`.
pub(crate) fn read_procs() -> Vec<Proc> {
    if Path::new("/proc/self/stat").exists() {
        return read_proc_fs();
    }
    let Ok(out) = rpc::busy::command("ps")
        .args(["-ax", "-o", "pid=,ppid=,rss=,time="])
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
    else {
        return Vec::new();
    };
    parse_ps(&String::from_utf8_lossy(&out.stdout))
}

fn read_proc_fs() -> Vec<Proc> {
    let Ok(dir) = std::fs::read_dir("/proc") else {
        return Vec::new();
    };
    dir.flatten()
        .filter_map(|entry| {
            let pid: u32 = entry.file_name().to_str()?.parse().ok()?;
            let stat = std::fs::read_to_string(entry.path().join("stat")).ok()?;
            // `pid (comm) state ppid …`: `comm` may hold parentheses, so cut after the last `)`.
            let fields: Vec<&str> = stat.rsplit_once(')')?.1.split_whitespace().collect();
            let ppid = fields.get(1)?.parse().ok()?;
            let ticks =
                fields.get(11)?.parse::<f64>().ok()? + fields.get(12)?.parse::<f64>().ok()?;
            let status = std::fs::read_to_string(entry.path().join("status")).unwrap_or_default();
            let kib = status
                .lines()
                .find_map(|line| line.strip_prefix("VmRSS:"))
                .and_then(|rest| rest.split_whitespace().next()?.parse::<u64>().ok())
                .unwrap_or(0);
            Some(Proc {
                pid,
                ppid,
                rss_bytes: kib * 1024,
                cpu_secs: ticks / TICKS,
            })
        })
        .collect()
}

/// `pid ppid rss-in-KiB cputime` rows, `cputime` as `[[dd-]hh:]mm:ss[.cc]`.
pub(crate) fn parse_ps(table: &str) -> Vec<Proc> {
    table
        .lines()
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            let pid = words.next()?.parse().ok()?;
            let ppid = words.next()?.parse().ok()?;
            let kib: u64 = words.next()?.parse().ok()?;
            Some(Proc {
                pid,
                ppid,
                rss_bytes: kib * 1024,
                cpu_secs: parse_clock(words.next()?)?,
            })
        })
        .collect()
}

fn parse_clock(text: &str) -> Option<f64> {
    let (days, rest) = match text.split_once('-') {
        Some((days, rest)) => (days.parse::<f64>().ok()?, rest),
        None => (0.0, text),
    };
    let mut secs = 0.0;
    for part in rest.split(':') {
        secs = secs * 60.0 + part.parse::<f64>().ok()?;
    }
    Some(days * 86400.0 + secs)
}

/// What the tree below `root` (itself included, however deep) holds: its programs' pids, their
/// resident memory in total, and each one's CPU seconds so far.
fn tree(procs: &[Proc], root: u32) -> (Vec<&Proc>, u64) {
    let mut children: HashMap<u32, Vec<&Proc>> = HashMap::new();
    for proc in procs {
        children.entry(proc.ppid).or_default().push(proc);
    }
    let mut found: Vec<&Proc> = procs.iter().filter(|p| p.pid == root).collect();
    let mut seen: HashSet<u32> = found.iter().map(|p| p.pid).collect();
    let mut at = 0;
    while let Some(&proc) = found.get(at) {
        let pid = proc.pid;
        at += 1;
        for child in children.get(&pid).into_iter().flatten() {
            if seen.insert(child.pid) {
                found.push(child);
            }
        }
    }
    let memory = found.iter().map(|p| p.rss_bytes).sum();
    (found, memory)
}

/// Percent of one core the `members` used over `elapsed` seconds. A program the previous sample
/// did not hold counts what it has used in all, when the Agent itself was there; with no earlier
/// sample of the Agent the reading is 0.
fn cpu_percent(members: &[&Proc], before: &HashMap<u32, f64>, known: bool, elapsed: f64) -> f64 {
    if !known || elapsed <= 0.0 {
        return 0.0;
    }
    let used: f64 = members
        .iter()
        .map(|p| (p.cpu_secs - before.get(&p.pid).copied().unwrap_or(0.0)).max(0.0))
        .sum();
    used / elapsed * 100.0
}

/// The size of the files under `root`, symlinks not followed; `None` when `root` is not there.
pub(crate) fn dir_size(root: &Path) -> Option<u64> {
    std::fs::symlink_metadata(root).ok()?;
    let mut total = 0;
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(meta) = entry.metadata() else { continue };
            if meta.is_dir() {
                pending.push(entry.path());
            } else {
                total += meta.len();
            }
        }
    }
    Some(total)
}

#[derive(Default)]
struct Disk {
    bytes: Option<u64>,
    walked: Option<Instant>,
    walking: bool,
}

#[derive(Default)]
struct State {
    at: Option<Instant>,
    last: Option<Resources>,
    /// CPU seconds of each program at the previous sample.
    cpu: HashMap<u32, f64>,
    /// The Agents the previous sample had.
    agents: HashSet<String>,
    /// The Agents whose Worktree the last sample walked.
    walked: HashSet<String>,
}

/// The Agents of one sample.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Resources {
    pub(crate) agents: Vec<AgentResources>,
}

/// How a sample reads each Worktree's disk (RE9023a).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum DiskRead<'a> {
    /// Start a walk of this Agent's Worktree when not walked in the last 30 s and wait for it;
    /// every other Worktree is as last walked.
    Walk(&'a str),
    /// Report each Worktree as last walked, `None` when never; start no walk.
    AsWalked,
}

type Seen = (u64, u64, Option<u64>);

type Walk = Arc<dyn Fn(&Path) -> Option<u64> + Send + Sync>;

pub(crate) struct Sampler {
    state: tokio::sync::Mutex<State>,
    disks: Arc<Mutex<HashMap<PathBuf, Disk>>>,
    walk: Walk,
    walked: Arc<tokio::sync::Notify>,
    /// RE9023: each Agent's numbers as last seen by `changed`.
    seen: Mutex<HashMap<String, Seen>>,
}

impl Default for Sampler {
    fn default() -> Self {
        Self {
            state: Default::default(),
            disks: Default::default(),
            walk: Arc::new(dir_size),
            walked: Default::default(),
            seen: Default::default(),
        }
    }
}

impl Sampler {
    /// RE9023: the Agents of `now` whose memory, CPU or disk differ from those last seen for
    /// them, or that were not seen; `now` becomes the last seen. CPU compares at one decimal.
    pub(crate) fn changed(&self, now: &Resources) -> Vec<String> {
        let mut seen = self.seen.lock();
        let next: HashMap<String, (u64, u64, Option<u64>)> = now
            .agents
            .iter()
            .map(|a| {
                let cpu = (a.cpu_percent * 10.0).round() as u64;
                (a.id.clone(), (a.memory_bytes, cpu, a.disk_bytes))
            })
            .collect();
        let moved = now
            .agents
            .iter()
            .filter(|a| seen.get(&a.id) != next.get(&a.id))
            .map(|a| a.id.clone())
            .collect();
        *seen = next;
        moved
    }

    /// The Resource use of `running` (Agent id and program pid) with `worktrees` (Agent id and
    /// Worktree path). A call within a second of the last returns the last one's numbers, with
    /// the walks `disk` asks for started when that last call started none (RE9023a).
    pub(crate) async fn sample(
        &self,
        running: &[(String, u32)],
        worktrees: &HashMap<String, PathBuf>,
        disk: DiskRead<'_>,
    ) -> Resources {
        let mut state = self.state.lock().await;
        let walked = match disk {
            DiskRead::Walk(id) => Some(id),
            DiskRead::AsWalked => None,
        };
        if let (Some(at), Some(last)) = (state.at, state.last.clone())
            && at.elapsed() < SHARE
        {
            let Some(id) = walked.filter(|id| !state.walked.contains(*id)) else {
                return last;
            };
            let paths = worktrees.get(id).into_iter().collect::<Vec<_>>();
            let result = with_disk(last, worktrees, &self.sizes(&paths).await);
            state.walked.insert(id.to_owned());
            state.last = Some(result.clone());
            return result;
        }
        let now = Instant::now();
        let elapsed = state
            .at
            .map_or(0.0, |at| now.duration_since(at).as_secs_f64());
        let procs = read_procs();
        let mut cpu = HashMap::new();
        let mut rows: Vec<(String, u64, f64)> = Vec::new();
        for (id, pid) in running {
            let (members, memory) = tree(&procs, *pid);
            let percent = cpu_percent(&members, &state.cpu, state.agents.contains(id), elapsed);
            cpu.extend(members.iter().map(|p| (p.pid, p.cpu_secs)));
            rows.push((id.clone(), memory, percent));
        }
        let paths: Vec<&PathBuf> = running
            .iter()
            .filter_map(|(id, _)| worktrees.get(id))
            .collect();
        // OC8711f: a result is kept for a Worktree only while it exists.
        self.disks
            .lock()
            .retain(|path, _| worktrees.values().any(|live| live == path));
        let mut sizes = self.last_sizes(&paths);
        if let Some(path) = walked.and_then(|id| worktrees.get(id)) {
            sizes.extend(self.sizes(&[path]).await);
        }
        let agents: Vec<AgentResources> = rows
            .into_iter()
            .map(|(id, memory_bytes, cpu_percent)| AgentResources {
                id,
                memory_bytes,
                cpu_percent,
                disk_bytes: None,
            })
            .collect();
        let result = with_disk(Resources { agents }, worktrees, &sizes);
        state.walked = walked.map(str::to_owned).into_iter().collect();
        state.agents = running.iter().map(|(id, _)| id.clone()).collect();
        state.cpu = cpu;
        state.at = Some(now);
        state.last = Some(result.clone());
        result
    }

    /// The size of each of `paths`: a walk is started for one not walked in the last 30 s, and
    /// waited for up to a second; a size not ready is the last one, or `None`.
    async fn sizes(&self, paths: &[&PathBuf]) -> HashMap<PathBuf, Option<u64>> {
        for path in paths {
            let mut disks = self.disks.lock();
            let disk = disks.entry((*path).clone()).or_default();
            let stale = disk.walked.is_none_or(|at| at.elapsed() >= DISK_TTL);
            if stale && !disk.walking {
                disk.walking = true;
                let (disks, path, walk, walked) = (
                    Arc::clone(&self.disks),
                    (*path).clone(),
                    Arc::clone(&self.walk),
                    Arc::clone(&self.walked),
                );
                std::thread::spawn(move || {
                    let bytes = walk(&path);
                    let mut disks = disks.lock();
                    if let Some(disk) = disks.get_mut(&path) {
                        disk.bytes = bytes;
                        disk.walked = Some(Instant::now());
                        disk.walking = false;
                    }
                    drop(disks);
                    walked.notify_waiters();
                });
            }
        }
        let deadline = tokio::time::Instant::now() + WALK_WAIT;
        loop {
            // Register before reading the predicate so completion cannot miss this waiter.
            let walked = self.walked.notified();
            let done = {
                let disks = self.disks.lock();
                paths
                    .iter()
                    .all(|path| disks.get(*path).is_none_or(|d| !d.walking))
            };
            if done || tokio::time::timeout_at(deadline, walked).await.is_err() {
                break;
            }
        }
        self.last_sizes(paths)
    }

    /// The size of each of `paths` as last walked: `None` for one never walked or not on disk.
    fn last_sizes(&self, paths: &[&PathBuf]) -> HashMap<PathBuf, Option<u64>> {
        let disks = self.disks.lock();
        paths
            .iter()
            .map(|path| {
                // A Worktree no longer on disk reads `None` whatever was walked before.
                let size = disks
                    .get(*path)
                    .and_then(|d| d.bytes)
                    .filter(|_| path.exists());
                ((*path).clone(), size)
            })
            .collect()
    }
}

/// `result` with the disk of each Agent whose Worktree `sizes` holds.
fn with_disk(
    mut result: Resources,
    worktrees: &HashMap<String, PathBuf>,
    sizes: &HashMap<PathBuf, Option<u64>>,
) -> Resources {
    for agent in &mut result.agents {
        if let Some(size) = worktrees.get(&agent.id).and_then(|path| sizes.get(path)) {
            agent.disk_bytes = *size;
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn proc(pid: u32, ppid: u32, rss_bytes: u64, cpu_secs: f64) -> Proc {
        Proc {
            pid,
            ppid,
            rss_bytes,
            cpu_secs,
        }
    }

    #[test]
    fn d8_memory_and_cpu_sum_the_whole_tree() {
        let procs = [
            proc(1, 0, 900, 9.0),
            proc(10, 1, 100, 1.0),
            proc(11, 10, 50, 2.0),
            proc(12, 11, 25, 3.0),
            proc(20, 1, 700, 7.0),
        ];
        let (members, memory) = tree(&procs, 10);

        assert_eq!(memory, 175);
        assert_eq!(
            members.iter().map(|p| p.pid).collect::<Vec<_>>(),
            [10, 11, 12]
        );
        let before = HashMap::from([(10, 0.5), (11, 1.0), (12, 2.0)]);
        // 0.5 + 1.0 + 1.0 seconds of CPU over 2 s.
        assert_eq!(cpu_percent(&members, &before, true, 2.0), 125.0);
    }

    #[test]
    fn d8_a_child_that_exits_leaves_the_sum() {
        let procs = [proc(10, 1, 100, 1.0), proc(11, 10, 50, 2.0)];
        assert_eq!(tree(&procs, 10).1, 150);
        assert_eq!(tree(&procs[..1], 10).1, 100);
    }

    #[test]
    fn d8_the_first_cpu_reading_is_zero() {
        let procs = [proc(10, 1, 100, 5.0)];
        let (members, _) = tree(&procs, 10);

        assert_eq!(cpu_percent(&members, &HashMap::new(), false, 1.0), 0.0);
        // A program started since the last sample counts all it has used.
        assert_eq!(cpu_percent(&members, &HashMap::new(), true, 10.0), 50.0);
    }

    #[test]
    fn d8_ps_rows_and_clocks_parse() {
        let rows = parse_ps("  10     1   2048   1:02.50\n  11    10    100 1-00:00:01\nnoise\n");

        assert_eq!(rows[0], proc(10, 1, 2048 * 1024, 62.5));
        assert_eq!(rows[1].cpu_secs, 86401.0);
        assert_eq!(rows.len(), 2);
    }

    #[test]
    fn d8_disk_is_the_worktrees_size_and_null_without_one() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("sub")).unwrap();
        std::fs::write(dir.path().join("a"), [0u8; 100]).unwrap();
        std::fs::write(dir.path().join("sub/b"), [0u8; 23]).unwrap();

        assert_eq!(dir_size(dir.path()), Some(123));
        assert_eq!(dir_size(&dir.path().join("gone")), None);
    }

    #[tokio::test]
    async fn d8_a_disk_size_is_cached_for_30_s_and_a_missing_worktree_reads_null() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a"), [0u8; 10]).unwrap();
        let sampler = Sampler::default();
        let path = dir.path().to_path_buf();

        assert_eq!(sampler.sizes(&[&path]).await[&path], Some(10));
        std::fs::write(dir.path().join("b"), [0u8; 5]).unwrap();
        assert_eq!(sampler.sizes(&[&path]).await[&path], Some(10));
        // Advance only the cache's stored completion time: expire it at D8's 30 s boundary.
        sampler.disks.lock().get_mut(&path).unwrap().walked =
            Some(Instant::now() - Duration::from_secs(30));
        assert_eq!(sampler.sizes(&[&path]).await[&path], Some(15));
        drop(dir);
        assert_eq!(sampler.sizes(&[&path]).await[&path], None);
    }

    #[tokio::test]
    async fn oc8711f_a_removed_worktrees_disk_size_is_dropped() {
        let root = tempfile::tempdir().unwrap();
        let me = std::process::id();
        let sampler = Sampler::default();
        let kept = root.path().join("kept");
        std::fs::create_dir(&kept).unwrap();
        for n in 0..200 {
            let gone = root.path().join(format!("w{n}"));
            std::fs::create_dir(&gone).unwrap();
            let running = [("kept".to_owned(), me), ("gone".to_owned(), me)];
            let both = HashMap::from([
                ("kept".to_owned(), kept.clone()),
                ("gone".to_owned(), gone.clone()),
            ]);
            sampler
                .sample(&running, &both, DiskRead::Walk("gone"))
                .await;
            assert!(sampler.disks.lock().contains_key(&gone));
            let only = HashMap::from([("kept".to_owned(), kept.clone())]);
            sampler.state.lock().await.at = Some(Instant::now() - Duration::from_secs(1));
            sampler
                .sample(&running[..1], &only, DiskRead::Walk("kept"))
                .await;
            assert!(!sampler.disks.lock().contains_key(&gone));
            sampler.state.lock().await.at = Some(Instant::now() - Duration::from_secs(1));
        }
        assert_eq!(sampler.disks.lock().len(), 1);
    }

    #[test]
    fn re9023_the_daemon_pushes_only_on_a_change() {
        let at = |memory_bytes, cpu_percent, disk_bytes| Resources {
            agents: vec![AgentResources {
                id: "a1".into(),
                memory_bytes,
                cpu_percent,
                disk_bytes,
            }],
        };
        let sampler = Sampler::default();

        assert_eq!(sampler.changed(&at(100, 1.0, Some(5))), ["a1"]);
        assert!(sampler.changed(&at(100, 1.0, Some(5))).is_empty());
        assert_eq!(sampler.changed(&at(200, 1.0, Some(5))), ["a1"]);
        assert_eq!(sampler.changed(&at(200, 1.0, Some(6))), ["a1"]);
        assert_eq!(sampler.changed(&at(200, 2.5, Some(6))), ["a1"]);
        assert!(sampler.changed(&at(200, 2.5, Some(6))).is_empty());
    }

    #[tokio::test]
    async fn d8_a_done_agent_has_no_entry() {
        let me = std::process::id();
        let sampler = Sampler::default();
        let both = [("a1".to_owned(), me), ("a2".to_owned(), me)];
        assert_eq!(
            sampler
                .sample(&both, &HashMap::new(), DiskRead::Walk("a1"))
                .await
                .agents
                .len(),
            2
        );

        // A second later `a2` is done: the caller no longer passes it.
        sampler.state.lock().await.at = Some(Instant::now() - Duration::from_secs(1));
        let got = sampler
            .sample(&both[..1], &HashMap::new(), DiskRead::Walk("a1"))
            .await;
        assert_eq!(
            got.agents.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(),
            ["a1"]
        );
    }

    #[tokio::test]
    async fn d8_a_disk_size_is_cached_for_30_s_and_the_walk_never_holds_the_call_past_1_s() {
        let dir = tempfile::tempdir().unwrap();
        let mut sampler = Sampler::default();
        let cached = dir.path().join("cached");
        let unknown = dir.path().join("unknown");
        std::fs::create_dir(&cached).unwrap();
        std::fs::create_dir(&unknown).unwrap();
        std::fs::write(cached.join("before"), [0; 7]).unwrap();
        assert_eq!(sampler.sizes(&[&cached]).await[&cached], Some(7));
        std::fs::write(cached.join("after"), [0; 2]).unwrap();
        sampler.disks.lock().get_mut(&cached).unwrap().walked =
            Some(Instant::now() - Duration::from_secs(30));

        // Block the actual walk, not the sampler state. Moving it onto the caller must fail
        // this bound too. The finite hold prevents that mutant from stranding the test thread.
        let release = Arc::new((std::sync::Mutex::new(false), std::sync::Condvar::new()));
        let shared = Arc::clone(&release);
        let (entered, arrivals) = std::sync::mpsc::channel();
        sampler.walk = Arc::new(move |path| {
            entered.send(()).unwrap();
            let (lock, ready) = &*shared;
            let _hold = ready
                .wait_timeout_while(lock.lock().unwrap(), Duration::from_secs(3), |released| {
                    !*released
                })
                .unwrap();
            dir_size(path)
        });
        let start = Instant::now();
        let sizes = tokio::time::timeout(
            Duration::from_millis(1500),
            sampler.sizes(&[&cached, &unknown]),
        )
        .await;
        let elapsed = start.elapsed();
        // Release both real walks even if the caller exceeded its budget.
        *release.0.lock().unwrap() = true;
        release.1.notify_all();
        assert!(elapsed < Duration::from_millis(1500));
        let sizes = sizes.expect("a walk must not hold the call past its budget");
        assert_eq!(arrivals.try_iter().count(), 2);
        assert_eq!(sizes[&cached], Some(7));
        assert_eq!(sizes[&unknown], None);
        let finished = sampler.sizes(&[&cached, &unknown]).await;
        assert_eq!(finished[&cached], Some(9));
        assert_eq!(finished[&unknown], Some(0));
    }

    #[tokio::test]
    async fn d8_two_calls_within_a_second_share_one_sample_and_a_done_agent_has_no_entry() {
        let sampler = Sampler::default();
        let me = std::process::id();
        let running = [("a1".to_owned(), me)];

        let first = sampler
            .sample(&running, &HashMap::new(), DiskRead::Walk("a1"))
            .await;
        let second = sampler
            .sample(&[], &HashMap::new(), DiskRead::Walk("a1"))
            .await;

        assert_eq!(first, second);
        assert_eq!(first.agents[0].id, "a1");
        assert!(first.agents[0].memory_bytes > 0);
        assert_eq!(first.agents[0].cpu_percent, 0.0);
        assert_eq!(first.agents[0].disk_bytes, None);
        let none = Sampler::default()
            .sample(&[], &HashMap::new(), DiskRead::Walk("a1"))
            .await;
        assert!(none.agents.is_empty());
    }

    #[tokio::test]
    async fn re9023a_the_5_s_check_walks_no_worktree_and_project_resources_walks_once() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().to_path_buf();
        let walks = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let mut sampler = Sampler::default();
        let counted = Arc::clone(&walks);
        sampler.walk = Arc::new(move |_| {
            counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Some(9)
        });
        sampler.disks.lock().insert(
            path.clone(),
            Disk {
                bytes: Some(5),
                walked: Some(Instant::now() - Duration::from_secs(31)),
                walking: false,
            },
        );
        let running = [("a1".to_owned(), std::process::id())];
        let worktrees = HashMap::from([("a1".to_owned(), path)]);

        let check = sampler
            .sample(&running, &worktrees, DiskRead::AsWalked)
            .await;
        assert_eq!(walks.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert_eq!(check.agents[0].disk_bytes, Some(5));

        // Within SHARE of the check: the call still starts the stale walk.
        let call = sampler
            .sample(&running, &worktrees, DiskRead::Walk("a1"))
            .await;
        assert_eq!(walks.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert_eq!(call.agents[0].disk_bytes, Some(9));
    }

    #[tokio::test]
    async fn re9131_project_resources_walks_only_the_asked_agent() {
        let dirs: Vec<_> = (0..3).map(|_| tempfile::tempdir().unwrap()).collect();
        let walked = Arc::new(Mutex::new(Vec::<PathBuf>::new()));
        let log = Arc::clone(&walked);
        let sampler = Sampler {
            walk: Arc::new(move |path| {
                log.lock().push(path.to_path_buf());
                Some(9)
            }),
            ..Sampler::default()
        };
        let ids = ["a", "b", "c"];
        let me = std::process::id();
        let running: Vec<_> = ids.iter().map(|id| (id.to_string(), me)).collect();
        let worktrees: HashMap<String, PathBuf> = ids
            .iter()
            .zip(&dirs)
            .map(|(id, dir)| (id.to_string(), dir.path().to_path_buf()))
            .collect();
        for dir in &dirs {
            sampler.disks.lock().insert(
                dir.path().to_path_buf(),
                Disk {
                    bytes: Some(5),
                    walked: Some(Instant::now() - Duration::from_secs(31)),
                    walking: false,
                },
            );
        }

        let check = sampler
            .sample(&running, &worktrees, DiskRead::AsWalked)
            .await;
        assert!(walked.lock().is_empty());
        assert_eq!(check.agents.len(), 3);

        let asked = sampler
            .sample(&running, &worktrees, DiskRead::Walk("a"))
            .await;
        assert_eq!(*walked.lock(), [dirs[0].path().to_path_buf()]);
        let disk = |r: &Resources| r.agents.iter().map(|a| a.disk_bytes).collect::<Vec<_>>();
        assert_eq!(disk(&asked), [Some(9), Some(5), Some(5)]);

        sampler
            .sample(&running, &worktrees, DiskRead::Walk("a"))
            .await;
        assert_eq!(walked.lock().len(), 1);
    }
}
