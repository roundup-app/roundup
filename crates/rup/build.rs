#![allow(clippy::disallowed_methods)] // a build script reads cargo's variables, not the Daemon's
//! HU21: `rup ci setup` pins the roundup commit rup was built from.
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-env-changed=ROUNDUP_COMMIT");
    println!("cargo:rerun-if-changed=../../.git/HEAD");
    let commit = std::env::var("ROUNDUP_COMMIT").ok().or_else(|| {
        let out = Command::new("git")
            .args(["rev-parse", "HEAD"])
            .output()
            .ok()?;
        out.status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
    });
    println!(
        "cargo:rustc-env=ROUNDUP_BUILD_COMMIT={}",
        commit.unwrap_or_default()
    );
}
