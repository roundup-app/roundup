//! U8892e on a Mac: finds the App's WebKit content process, runs `footprint <pid>`, saves its output for `just perf --webview-footprint` and prints the figure.
//! The driver that opens the Agents and Terminals reports how many it opened.
#![allow(clippy::print_stderr)] // a command-line tool: its failures reach the user on stderr

use std::path::PathBuf;
use std::process::{Command, ExitCode};

use clap::Parser;
use perf::footprint::judge;
use sysinfo::{ProcessesToUpdate, System};

/// Read the web view's footprint after 10 Agents and 10 Terminals were opened once.
#[derive(Parser)]
struct Args {
    /// Agents the driver opened.
    #[arg(long)]
    agents: usize,
    /// Terminals the driver opened.
    #[arg(long)]
    terminals: usize,
    /// The WebKit content process; found by name when it is the only one.
    #[arg(long)]
    pid: Option<u32>,
    #[arg(long, default_value = "target/perf-webview-footprint.txt")]
    out: PathBuf,
}

fn content_pid() -> Option<u32> {
    let mut system = System::new();
    system.refresh_processes(ProcessesToUpdate::All, true);
    let mut found = system
        .processes()
        .iter()
        .filter(|(_, process)| process.name().to_string_lossy().contains("WebContent"))
        .map(|(pid, _)| pid.as_u32());
    let first = found.next()?;

    found.next().is_none().then_some(first)
}

fn main() -> ExitCode {
    perf::report::init();
    let args = Args::parse();
    let Some(pid) = args.pid.or_else(content_pid) else {
        log::warn!("no single WebKit content process found; pass --pid");
        return ExitCode::from(2);
    };
    let printed = match Command::new("footprint").arg(pid.to_string()).output() {
        Ok(output) => String::from_utf8_lossy(&output.stdout).into_owned(),
        Err(error) => {
            log::warn!("footprint {pid} did not run: {error}");
            return ExitCode::from(2);
        }
    };
    if let Err(error) = std::fs::write(&args.out, &printed) {
        log::warn!("cannot write {}: {error}", args.out.display());
        return ExitCode::from(2);
    }
    let (code, line) = judge(&printed, pid, args.agents, args.terminals);
    if code == 2 {
        log::warn!("{line}");
    } else {
        println!("{line}");
    }

    ExitCode::from(code)
}
