//! U9571a-U9571d: a spawned child's first prompt reaches an idle input, a silent child is not
//! `working` for good, spawns made together each deliver, and a held session keeps its prompt.
//! The fake `claude` records every byte typed into its Terminal and takes no turn from a note, as
//! an idle Claude Code does; the test plays its `SessionStart`.

use std::time::Duration;

use contracts::Kind;

use crate::common::{Fixture, PATIENCE, star, status_of, until_file};
use crate::steer::{past_the_bound, read, signal, steer, typed, until_typed};

/// What a first prompt types: a bracketed paste, submitted.
fn paste(text: &str) -> String {
    format!("\x1b[200~{text}\x1b[201~\r")
}

const GRACE: Duration = Duration::from_millis(100);

/// A spawn with a first prompt whose child reads no note: the grace is short, the bound long.
async fn spawned(script: &str) -> Fixture {
    let mut f = Fixture::running(script);
    f.agents = f
        .agents
        .with_channel_wait(false)
        .with_first_prompt_bound(Duration::from_secs(60))
        .with_first_note_grace(GRACE)
        .with_steer_bound(Duration::from_secs(30));
    f
}

#[tokio::test]
async fn u9571a_an_idle_child_starts_a_turn_from_its_first_prompt() {
    let f = spawned(crate::common::GATED).await;
    star(f.dir.path());
    let node = f.spawn(None, Some("build it")).await.unwrap();
    until_file(&f.dir.path().join("ready")).await;
    signal(&f, &node.id, "SessionStart").await;
    let text = paste("build it");
    assert_eq!(until_typed(&f, text.len()).await, text);
    tokio::time::sleep(GRACE * 3).await;
    assert_eq!(read(&typed(&f)), text, "the prompt was typed twice");
}

#[tokio::test]
async fn u9571b_a_silent_starting_child_becomes_idle_after_the_bound() {
    let (f, id) = past_the_bound().await;
    f.until(|tree| status_of(tree, &id).kind == Kind::Idle)
        .await;
}

#[tokio::test]
async fn u9571b_agent_prompt_reaches_a_child_that_was_silent() {
    let (f, id) = past_the_bound().await;
    f.until(|tree| status_of(tree, &id).kind == Kind::Idle)
        .await;
    star(f.dir.path());
    while !typed(&f).exists() {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let f = std::sync::Arc::new(f);
    let call = steer(&f, &id, "again");
    until_typed(&f, paste("again").len()).await;
    assert!(!call.is_finished(), "refused as working");
}

#[tokio::test]
async fn u9571c_spawns_made_together_each_get_their_own_prompt() {
    let each = "stty raw -echo; D=\"$(dirname \"$0\")\"; echo 1 > \"$D/ready-$$\"; \
        printf '\\033]0;\\342\\234\\263 Claude Code\\007'; exec cat > \"$D/typed-$$\"";
    let f = spawned(each).await;
    let mut ids = Vec::new();
    for n in 0..4 {
        ids.push(
            f.spawn(None, Some(&format!("prompt {n}")))
                .await
                .unwrap()
                .id
                .clone(),
        );
    }
    for id in ids.iter().rev() {
        signal(&f, id, "SessionStart").await;
    }
    let typed_files = || -> Vec<String> {
        std::fs::read_dir(f.dir.path())
            .unwrap()
            .filter_map(|e| {
                let e = e.ok()?;
                e.file_name()
                    .to_string_lossy()
                    .starts_with("typed-")
                    .then(|| read(&e.path()))
            })
            .collect()
    };
    tokio::time::timeout(PATIENCE, async {
        while typed_files().iter().filter(|t| t.ends_with('\r')).count() < 4 {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("each child gets its prompt: {:?}", typed_files()));
    let mut got = typed_files();
    got.sort();
    let mut want: Vec<_> = (0..4).map(|n| paste(&format!("prompt {n}"))).collect();
    want.sort();
    assert_eq!(got, want);
}

#[tokio::test]
async fn u9571d_a_prompt_held_behind_a_vendor_question_is_delivered_after_it_is_answered() {
    let f = spawned(crate::common::GATED).await;
    let node = f.spawn(None, Some("build it")).await.unwrap();
    until_file(&f.dir.path().join("ready")).await;
    tokio::time::sleep(GRACE * 4).await;
    assert_eq!(read(&typed(&f)), "", "typed while the question was open");
    star(f.dir.path());
    signal(&f, &node.id, "SessionStart").await;
    let text = paste("build it");
    assert_eq!(until_typed(&f, text.len()).await, text);
}
