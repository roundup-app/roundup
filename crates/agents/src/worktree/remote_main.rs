//! U7693: whether the remote's main has moved, and fetching it. Both calls talk to the network, so
//! neither holds the runner's lock (`Git::hold`) while it waits: a read of the same Project's
//! files answers meanwhile.

use std::io::Read;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::Stdio;
use std::time::{Duration, Instant};
use wait_timeout::ChildExt;

use contracts::agent::{FetchedMain, RemoteMain};
use rpc::RpcError;

use super::Git;
use super::error::WorktreeError;
use super::remote::argv;

const READ_LIMIT: Duration = Duration::from_secs(5);
const FETCH_LIMIT: Duration = Duration::from_secs(60);
/// G2c: the time a new Worktree's start waits on the remote, over every call it makes.
const START_LIMIT: Duration = Duration::from_secs(5);

/// Never a prompt: git asks nothing on a terminal and ssh runs in batch mode, on top of the
/// owner's own ssh command (`GIT_SSH_COMMAND`, else `core.sshCommand`, else `ssh`).
const NEVER_PROMPT: &str = r#"GIT_TERMINAL_PROMPT=0 GIT_SSH_COMMAND="${GIT_SSH_COMMAND:-$(git config --get core.sshCommand || echo ssh)} -o BatchMode=yes" exec git "$@""#;

/// The remote's default branch as the repository last fetched it: its name and the commit id
/// `refs/remotes/origin/<name>` holds. `None` with no `origin` or no `origin/HEAD`.
struct Fetched {
    name: String,
    id: String,
}

fn unreachable(cause: impl Into<String>) -> RpcError {
    WorktreeError::RemoteUnreachable(cause.into()).into()
}

impl Git {
    fn fetched_main(&self, repo: &Path) -> Option<Fetched> {
        let full = self
            .run(
                repo,
                &["symbolic-ref", "--short", "refs/remotes/origin/HEAD"],
            )
            .ok()?;
        let name = full.strip_prefix("origin/")?.to_owned();
        let id = self.commit_at(repo, &format!("refs/remotes/origin/{name}^{{commit}}"))?;
        Some(Fetched { name, id })
    }

    /// One `ls-remote` of the default branch against the ref the repository holds; nothing is
    /// fetched, written or counted.
    pub fn remote_main(&self, repo: &Path) -> Result<RemoteMain, RpcError> {
        let Some(local) = self.fetched_main(repo) else {
            return Ok(RemoteMain::None);
        };
        let reference = format!("refs/heads/{}", local.name);
        let out = self.network(repo, &["ls-remote", "origin", &reference], READ_LIMIT)?;
        let remote = out
            .lines()
            .find_map(|line| line.split_once('\t').filter(|(_, name)| *name == reference))
            .map(|(id, _)| id)
            .ok_or_else(|| unreachable(format!("the remote has no branch {}", local.name)))?;
        Ok(if remote == local.id {
            RemoteMain::Current
        } else {
            RemoteMain::Moved
        })
    }

    /// Fetch the default branch into `refs/remotes/origin/<it>` alone, and count the commits
    /// that brought onto it. No pull, merge or rebase: the folder is untouched.
    pub fn fetch_remote_main(&self, repo: &Path) -> Result<FetchedMain, RpcError> {
        let Some(before) = self.fetched_main(repo) else {
            return Err(unreachable("the repository has no remote main to fetch"));
        };
        let refspec = format!("+refs/heads/{0}:refs/remotes/origin/{0}", before.name);
        self.network(
            repo,
            &[
                "-c",
                "gc.auto=0",
                "-c",
                "maintenance.auto=false",
                "fetch",
                "--no-tags",
                "--no-write-fetch-head",
                "--no-recurse-submodules",
                "origin",
                &refspec,
            ],
            FETCH_LIMIT,
        )?;
        let after = self
            .fetched_main(repo)
            .ok_or_else(|| unreachable("the fetch left no remote main"))?;
        let commits = self
            .run(
                repo,
                &["rev-list", "--count", &after.id, &format!("^{}", before.id)],
            )
            .map_err(unreachable)?
            .parse()
            .unwrap_or(0);
        Ok(FetchedMain { commits })
    }

    /// G2c: the commit a new branch starts on, so no new Worktree starts on code older than the
    /// remote's. A `named` branch origin holds starts at origin's tip; otherwise `base`'s
    /// upstream when `head` is behind it, else `head`. Each ref is fetched first, all within
    /// `START_LIMIT`; a remote that does not answer leaves the refs last fetched, and says so.
    pub(super) fn fresh_start(
        &self,
        repo: &Path,
        head: &str,
        base: &str,
        named: Option<&str>,
    ) -> String {
        let until = Instant::now() + self.network_limit.unwrap_or(START_LIMIT);
        if let Some(name) = named {
            let tracking = format!("refs/remotes/origin/{name}");
            self.fetch_ref(
                repo,
                "origin",
                &format!("+refs/heads/{name}:{tracking}"),
                until,
            );
            if let Some(tip) = self
                .renewed()
                .commit_at(repo, &format!("{tracking}^{{commit}}"))
            {
                return tip;
            }
        }
        let config = |key: String| self.run(repo, &["config", "--get", &key]).ok();
        let (Some(remote), Some(merge), Ok(tracking)) = (
            config(format!("branch.{base}.remote")),
            config(format!("branch.{base}.merge")),
            self.run(
                repo,
                &[
                    "rev-parse",
                    "--symbolic-full-name",
                    &format!("{base}@{{upstream}}"),
                ],
            ),
        ) else {
            return head.to_owned();
        };
        self.fetch_ref(repo, &remote, &format!("+{merge}:{tracking}"), until);
        // The fetch may outlast a bounded plan's budget; the reads after it get their own.
        let after = self.renewed();
        match after.commit_at(repo, &format!("{tracking}^{{commit}}")) {
            Some(upstream)
                if after
                    .run(repo, &["merge-base", "--is-ancestor", head, &upstream])
                    .is_ok() =>
            {
                upstream
            }
            _ => head.to_owned(),
        }
    }

    /// One `refspec` from `remote` into its tracking ref, ended at `until`; a failure is logged.
    fn fetch_ref(&self, repo: &Path, remote: &str, refspec: &str, until: Instant) {
        let left = until.saturating_duration_since(Instant::now());
        let fetched = self.network(
            repo,
            &[
                "-c",
                "gc.auto=0",
                "-c",
                "maintenance.auto=false",
                "fetch",
                "--no-tags",
                "--no-write-fetch-head",
                "--no-recurse-submodules",
                remote,
                refspec,
            ],
            left,
        );
        if let Err(err) = fetched {
            eprintln!("worktree: new Worktree start: fetch {refspec} failed: {err}");
        }
    }

    /// `git <args>` in `repo`, here or on the Project's Machine, never prompting and ended after
    /// `limit`. Stdout on success; git's stderr in full on failure.
    pub(super) fn network(
        &self,
        repo: &Path,
        args: &[&str],
        limit: Duration,
    ) -> Result<String, RpcError> {
        let limit = self.network_limit.unwrap_or(limit);
        let mut command = argv(["sh", "-c", NEVER_PROMPT, "sh"]);
        command.extend(args.iter().map(|arg| (*arg).to_owned()));
        let (status, stdout, stderr) = match self.remote().map_err(unreachable)? {
            Some(machine) => {
                let out = self
                    .exec_on(&machine, repo, &command, limit)
                    .map_err(unreachable)?;
                (out.status, out.stdout, out.stderr)
            }
            None => self.spawn_bounded(repo, &command, limit)?,
        };
        if status.success() {
            return Ok(String::from_utf8_lossy(&stdout).trim_end().to_owned());
        }
        let cause = String::from_utf8_lossy(&stderr).trim().to_owned();
        Err(unreachable(if cause.is_empty() {
            format!("git {} failed", args.join(" "))
        } else {
            cause
        }))
    }

    fn spawn_bounded(
        &self,
        repo: &Path,
        command: &[String],
        limit: Duration,
    ) -> Result<(std::process::ExitStatus, Vec<u8>, Vec<u8>), RpcError> {
        let io = |err: std::io::Error| unreachable(err.to_string());
        let mut stdout = tempfile::tempfile().map_err(io)?;
        let mut stderr = tempfile::tempfile().map_err(io)?;
        let Some((program, args)) = command.split_first() else {
            return Err(unreachable("no git command to run".to_owned()));
        };
        let mut child = rpc::busy::command(program)
            .args(args)
            .current_dir(repo)
            .env("PATH", &self.path)
            .stdin(Stdio::null())
            .stdout(stdout.try_clone().map_err(io)?)
            .stderr(stderr.try_clone().map_err(io)?)
            .process_group(0)
            .spawn()
            .map_err(io)?;
        let waited = child.wait_timeout(limit).map_err(io);
        // The group ends whether git finished or not: a hook or ssh must not outlive the call.
        if let Some(pid) = i32::try_from(child.id())
            .ok()
            .and_then(rustix::process::Pid::from_raw)
        {
            let _ = rustix::process::kill_process_group(pid, rustix::process::Signal::KILL);
        }
        let Some(status) = waited? else {
            let _ = child.wait();
            return Err(unreachable(format!(
                "the remote did not answer within {} ms",
                limit.as_millis()
            )));
        };
        let read = |file: &mut std::fs::File| {
            let mut bytes = Vec::new();
            std::io::Seek::rewind(file)
                .and_then(|()| file.read_to_end(&mut bytes))
                .map_err(io)?;
            Ok::<_, RpcError>(bytes)
        };
        Ok((status, read(&mut stdout)?, read(&mut stderr)?))
    }
}
