//! HU12a: the GitHub channel's read side. It lists `refs/roundup/runs/` through the user's `gh`
//! with the last ETag, fetches a changed run's refs by git, and hands each CI report to the apply
//! function in `seq` order. It reads on opening and then every `EVERY` while a hold has unfinished
//! CI work; a 304 answer reads nothing, and GitHub does not count it against the user's allowance.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::path::PathBuf;
use std::time::Duration;

use contracts::ci::{CiKind, CiReport};
use rpc::RpcError;
use serde::Deserialize;

use crate::github;

/// The wait between two listings while a hold has unfinished CI work.
pub const EVERY: Duration = Duration::from_secs(5);

const RUNS: &str = "refs/roundup/runs/";
const READ: &str = "refs/roundup/read/";
const FILE: &str = "reports.jsonl";

#[derive(Deserialize)]
struct Listed {
    r#ref: String,
    object: Object,
}

#[derive(Deserialize)]
struct Object {
    sha: String,
}

/// One repo's channel: the Project's folder, whose `origin` and `gh` repo are the same.
pub struct Channel {
    dir: PathBuf,
    gh: OsString,
    every: Duration,
    etag: Option<String>,
    applied_sha: BTreeMap<String, String>,
    applied_seq: BTreeMap<String, u64>,
    unfinished: BTreeSet<String>,
}

/// A report that ends its hold's CI work once applied.
fn last(kind: &CiKind) -> bool {
    matches!(
        kind,
        CiKind::Question { .. } | CiKind::Landed | CiKind::Capped
    )
}

fn seq(report: &CiReport) -> u64 {
    report
        .report
        .rsplit(':')
        .next()
        .and_then(|n| n.parse().ok())
        .unwrap_or(0)
}

/// `gh api -i` prints the status line and headers, a blank line, then the body.
fn split_response(text: &str) -> (Option<String>, &str) {
    let (head, body) = text
        .split_once("\r\n\r\n")
        .or_else(|| text.split_once("\n\n"))
        .unwrap_or(("", text));
    let etag = head.lines().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        name.trim()
            .eq_ignore_ascii_case("etag")
            .then(|| value.trim().to_owned())
    });
    (etag, body)
}

async fn git(dir: &std::path::Path, args: &[&str]) -> Result<String, RpcError> {
    let out = tokio::process::Command::new("git")
        .args(args)
        .current_dir(dir)
        .stdin(std::process::Stdio::null())
        .output()
        .await
        .map_err(|err| RpcError::internal(format!("git could not run: {err}")))?;
    if !out.status.success() {
        return Err(RpcError::internal(format!(
            "git {} failed",
            args.first().copied().unwrap_or("")
        )));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

impl Channel {
    pub fn new(dir: PathBuf) -> Self {
        Self::with_gh(dir, github::program(), EVERY)
    }

    /// A channel running `gh` as `gh` and listing every `every`; a test names a fake.
    pub fn with_gh(dir: PathBuf, gh: OsString, every: Duration) -> Self {
        Self {
            dir,
            gh,
            every,
            etag: None,
            applied_sha: BTreeMap::new(),
            applied_seq: BTreeMap::new(),
            unfinished: BTreeSet::new(),
        }
    }

    /// A hold with CI work: reading goes on until its last report applies.
    pub fn watch(&mut self, hold: &str) {
        self.unfinished.insert(hold.to_owned());
    }

    /// The hold ended with no run left, so it has no report to wait for.
    pub fn ended(&mut self, hold: &str) {
        self.unfinished.remove(hold);
    }

    pub fn unfinished(&self) -> bool {
        !self.unfinished.is_empty()
    }

    /// Reads once, as on opening, then every `every` while a hold is unfinished. A listing that
    /// fails is tried again at the next tick; the first failure is what it returns at the end.
    pub async fn run(
        &mut self,
        apply: &mut impl FnMut(&CiReport) -> Result<(), RpcError>,
    ) -> Result<(), RpcError> {
        let mut failed = self.poll(apply).await.err();
        let mut ticks =
            tokio::time::interval_at(tokio::time::Instant::now() + self.every, self.every);
        ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        while self.unfinished() {
            ticks.tick().await;
            if let Err(err) = self.poll(apply).await {
                failed.get_or_insert(err);
            }
        }
        failed.map_or(Ok(()), Err)
    }

    /// One listing, and for a changed ref its fetch and the apply of each new report. Anything
    /// that fails leaves the ETag as it was, so the next listing answers 200 and reads it again.
    pub async fn poll(
        &mut self,
        apply: &mut impl FnMut(&CiReport) -> Result<(), RpcError>,
    ) -> Result<(), RpcError> {
        let mut args = vec![
            "api".to_owned(),
            "-i".to_owned(),
            "repos/{owner}/{repo}/git/matching-refs/roundup/runs/".to_owned(),
        ];
        if let Some(etag) = &self.etag {
            args.extend(["-H".to_owned(), format!("If-None-Match: {etag}")]);
        }
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let text = match github::run(&self.gh, &self.dir, &args, None).await {
            Ok(text) => text,
            Err(err) if err.message.contains("304") => return Ok(()),
            Err(err) => return Err(err),
        };
        let (etag, body) = split_response(&text);
        let listed: Vec<Listed> = serde_json::from_str(body)
            .map_err(|_| RpcError::internal("gh printed a ref list that is not JSON"))?;
        let changed: Vec<&Listed> = listed
            .iter()
            .filter(|l| self.applied_sha.get(&l.r#ref) != Some(&l.object.sha))
            .collect();
        let keys: BTreeSet<&str> = changed
            .iter()
            .filter_map(|l| l.r#ref.strip_prefix(RUNS)?.split('/').next())
            .collect();
        for key in keys {
            let spec = format!("+{RUNS}{key}/*:{READ}{key}/*");
            git(
                &self.dir,
                &["fetch", "--no-tags", "--quiet", "origin", &spec],
            )
            .await?;
        }
        for l in changed {
            let local = l.r#ref.replacen(RUNS, READ, 1);
            self.apply_ref(&local, &l.r#ref, apply).await?;
            self.applied_sha
                .insert(l.r#ref.clone(), l.object.sha.clone());
        }
        self.etag = etag;
        Ok(())
    }

    async fn apply_ref(
        &mut self,
        local: &str,
        remote: &str,
        apply: &mut impl FnMut(&CiReport) -> Result<(), RpcError>,
    ) -> Result<(), RpcError> {
        let text = git(&self.dir, &["show", &format!("{local}:{FILE}")]).await?;
        let mut reports: Vec<CiReport> = text
            .lines()
            .filter_map(|line| serde_json::from_str(line).ok())
            .collect();
        reports.sort_by_key(seq);
        for report in reports {
            let done = self.applied_seq.get(remote).copied().unwrap_or(0);
            if seq(&report) <= done {
                continue;
            }
            apply(&report)?;
            self.applied_seq.insert(remote.to_owned(), seq(&report));
            if last(&report.kind) {
                self.unfinished.remove(&report.hold);
            }
        }
        Ok(())
    }
}
