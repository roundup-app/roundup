//! A8473i: a test never touches the owner's herdr-core session `roundup`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![allow(clippy::disallowed_methods)] // reads the real HOME to prove the owner's state is untouched
use std::collections::BTreeMap;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use contracts::terminal::SpawnParams;
use rpc::Bus;
use terminal::Terminals;

fn owners_state() -> Vec<(String, std::time::SystemTime)> {
    let Some(home) = std::env::var_os("HOME") else {
        return Vec::new();
    };
    let Ok(read) = std::fs::read_dir(Path::new(&home).join(".local/state/herdr-core")) else {
        return Vec::new();
    };
    let mut all: Vec<_> = read
        .flatten()
        .map(|e| {
            (
                e.file_name().to_string_lossy().into_owned(),
                e.metadata().and_then(|m| m.modified()).unwrap(),
            )
        })
        .collect();
    all.sort();
    all
}

#[tokio::test]
async fn a8473i_no_test_reaches_the_owners_session() {
    let before = owners_state();
    let dir = tempfile::tempdir().unwrap();
    let exe = std::env::current_exe().unwrap();
    let test_core = exe
        .ancestors()
        .skip(1)
        .take(2)
        .map(|d| d.join("herdr-core-test"))
        .find(|core| core.is_file())
        .expect("herdr-core-test is built beside the test binary");
    let wrapper = dir.path().join("core");
    std::fs::write(
        &wrapper,
        format!(
            "#!/bin/sh\necho \"$HOME\" > '{d}/home'\necho \"$@\" > '{d}/argv'\nexec '{bin}' \"$@\"\n",
            d = dir.path().display(),
            bin = test_core.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o755)).unwrap();

    // The Daemon names the owner's session, as an App's does.
    let terminals = Terminals::open(dir.path(), Bus::new())
        .unwrap()
        .with_core(&wrapper)
        .with_session("roundup");
    terminals
        .spawn_owned(
            SpawnParams {
                cwd: dir.path().to_string_lossy().into_owned(),
                command: Some(vec!["cat".to_owned()]),
                env: BTreeMap::new(),
                unset: Vec::new(),
                cols: 80,
                rows: 24,
                machine: None,
            },
            "t",
        )
        .await
        .unwrap();
    terminals.close_owned_by("t").await.unwrap();
    drop(terminals);

    let argv = std::fs::read_to_string(dir.path().join("argv")).unwrap();
    let session = argv
        .split_whitespace()
        .skip_while(|word| *word != "--session")
        .nth(1)
        .unwrap();
    assert_ne!(session, "roundup", "{argv}");
    let home = std::fs::read_to_string(dir.path().join("home")).unwrap();
    let real = std::env::var("HOME").unwrap_or_default();
    assert!(!home.trim().is_empty() && home.trim() != real, "{home}");
    assert_eq!(owners_state(), before);
}
