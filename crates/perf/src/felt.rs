//! FC8936: the figures users feel. The echo budget is a difference to a plain terminal; the web view's memory is the App's WebKit content process footprint.

use crate::budget::{Budget, Miss};

/// Metrics only a Mac run with the App open can read (`--webview-footprint`); a run without the reading judges the rest.
pub const APP_OBSERVED: [&str; 1] = ["webview_footprint_mb"];

/// A difference of exactly the limit passes; a float sum such as 2.0 + 14.3 must not fail on rounding.
const EPSILON: f64 = 1e-9;

/// The `keystroke_p95_ms` limit as a difference: the Daemon's echo p95 may sit this far above a plain PTY running `cat` (`probe.py N pty`) measured on the same Mac.
pub fn echo_over_plain(daemon_p95_ms: f64, plain_p95_ms: f64, budget: &Budget) -> Option<Miss> {
    let limit = budget.limit?;

    (daemon_p95_ms - plain_p95_ms > limit + EPSILON).then_some(Miss::OverLimit { limit })
}

/// The first `Footprint:` figure of `footprint <pid>` output, in MB.
pub fn parse_footprint_mb(printed: &str) -> Option<f64> {
    printed.lines().find_map(|line| {
        let mut words = line.split_once("Footprint:")?.1.split_whitespace();
        let value: f64 = words.next()?.parse().ok()?;
        let per_mb = match words.next()? {
            "KB" => 1.0 / 1024.0,
            "MB" => 1.0,
            "GB" => 1024.0,
            _ => return None,
        };

        Some(value * per_mb)
    })
}

/// `webview_footprint_mb` against its `limit` in `budgets.json`; `None` is a pass.
pub fn webview_over_limit(printed: &str, budget: &Budget) -> Result<Option<Miss>, String> {
    let mb = parse_footprint_mb(printed).ok_or("no Footprint figure in the footprint output")?;

    Ok(budget
        .limit
        .filter(|&limit| mb > limit)
        .map(|limit| Miss::OverLimit { limit }))
}
