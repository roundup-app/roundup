//! MC86, MC87: herdr-core is installed on a machine over the user's own ssh and nothing else.

use std::ffi::OsStr;
use std::process::Stdio;

use tokio::process::Command;

use crate::error::{Error, Result};

/// HM7589a's command, run on the machine.
const STEP_ONE: &str = "curl -fsSL https://releases.herdr.dev/core/install.sh | sh";

/// Links the installed `herdr-core` into `/usr/local/bin`, on the PATH a non-interactive ssh gets
/// (ADR 0012), with `sudo -n` when the user cannot write there. A machine with none to link
/// fails the check after it, not here.
const STEP_TWO: &str = r#"p=$(command -v herdr-core 2>/dev/null); if [ -z "$p" ]; then for c in "$HOME/.local/bin/herdr-core" "$HOME/.herdr/bin/herdr-core" "$HOME/.cargo/bin/herdr-core" "$HOME/bin/herdr-core"; do if [ -x "$c" ]; then p=$c; break; fi; done; fi; [ -n "$p" ] || exit 0; ln -sf "$p" /usr/local/bin/herdr-core 2>/dev/null || sudo -n ln -sf "$p" /usr/local/bin/herdr-core 2>/dev/null || true"#;

const CHECK: &str = "herdr-core --version";

/// Runs `<ssh> -T -o BatchMode=yes -- <host> <script>`; `Ok` carries stdout. A nonzero exit fails
/// with ssh's last stderr line.
async fn run(ssh: &OsStr, host: &str, script: &str) -> Result<String> {
    let out = Command::new(ssh)
        .args(["-T", "-o", "BatchMode=yes", "--", host])
        .arg(script)
        .stdin(Stdio::null())
        .kill_on_drop(true)
        .output()
        .await?;
    if out.status.success() {
        return Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned());
    }
    let stderr = String::from_utf8_lossy(&out.stderr);
    let last = stderr.lines().rev().map(str::trim).find(|l| !l.is_empty());
    Err(Error::Install(last.unwrap_or("ssh failed").to_owned()))
}

/// Installs herdr-core on `host`, puts it on the host's ssh PATH and answers what
/// `herdr-core --version` prints there; installed counts only when that check answered.
pub async fn install_core(ssh: impl AsRef<OsStr>, host: &str) -> Result<String> {
    let ssh = ssh.as_ref();
    run(ssh, host, STEP_ONE).await?;
    run(ssh, host, STEP_TWO).await?;
    match run(ssh, host, CHECK).await {
        Ok(version) if !version.is_empty() => Ok(version),
        _ => Err(Error::NotOnPath),
    }
}
