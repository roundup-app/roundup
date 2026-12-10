use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use sha2::{Digest, Sha256};

use crate::common::{open, sh, until_exit};

/// Real bytes from Claude Code 2.1.323 with hold's view mod: 3 APCs, 300 placeholder cells.
fn fixture() -> Vec<u8> {
    let text: String = include_str!("../fixtures/claude-code-kitty-u1.hex")
        .split_whitespace()
        .collect();
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap())
        .collect()
}

/// A Terminal whose program prints the fixture, and what its subscribers received.
async fn played(dir: &tempfile::TempDir) -> (terminal::Terminals, String, String) {
    let bin = dir.path().join("fixture.bin");
    std::fs::write(&bin, fixture()).unwrap();
    let (terminals, _) = open(dir);
    let mut spawned = terminals
        .spawn(sh(dir.path(), &format!("cat '{}'", bin.display())))
        .await
        .unwrap();
    let (printed, _) = until_exit(&mut spawned).await;
    (terminals, spawned.id.clone(), printed)
}

fn pictures_in(printed: &str) -> Vec<&str> {
    printed
        .split("\x1b]7503;")
        .skip(1)
        .map(|rest| rest.split("\x1b\\").next().unwrap())
        .collect()
}

#[tokio::test]
async fn u5984b_a_picture_keeps_the_cells_it_arrived_in() {
    let dir = tempfile::tempdir().unwrap();
    let (terminals, id, _) = played(&dir).await;
    let snapshot = terminals.snapshot(&id).unwrap();
    let mut shown = vt100::Parser::new(snapshot.rows, snapshot.cols, 0);
    shown.process(&STANDARD.decode(snapshot.data).unwrap());
    let mut plain = vt100::Parser::new(24, 80, 0);
    plain.process(&fixture());
    assert_eq!(shown.screen().contents(), plain.screen().contents());
    assert_eq!(shown.screen().contents().matches('\u{10eeee}').count(), 300);
}

#[tokio::test]
async fn u5984c_the_stream_carries_a_path_never_picture_bytes() {
    let dir = tempfile::tempdir().unwrap();
    let (_, _, printed) = played(&dir).await;
    assert!(!printed.contains("\x1b_G"));
    let found = pictures_in(&printed);
    assert_eq!(found.len(), 1);
    assert!(found[0].len() < 512);
    let path = found[0]
        .split(';')
        .find_map(|field| field.strip_prefix("path="))
        .unwrap();
    let png = std::fs::read(path).unwrap();
    let digest: String = Sha256::digest(&png)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    assert!(path.ends_with(&format!("{digest}.png")));
    assert!(png.starts_with(b"\x89PNG"));
}

#[tokio::test]
async fn u5984d_a_snapshot_lists_the_pictures_the_log_references() {
    let dir = tempfile::tempdir().unwrap();
    let (terminals, id, printed) = played(&dir).await;
    let path = pictures_in(&printed)[0]
        .split(';')
        .find_map(|field| field.strip_prefix("path="))
        .unwrap()
        .to_owned();
    let listed = terminals.snapshot(&id).unwrap().pictures.unwrap();
    assert_eq!(listed.get("7161573"), Some(&path));
    assert!(std::path::Path::new(&path).exists());
    terminals.kill(&id).await.ok();
}
