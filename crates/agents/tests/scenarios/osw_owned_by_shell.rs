//! OSW1, OSW2: the Rail counts the files a shell or REPL call changed (`scenarios/owned-by-shell.md`).

use std::path::{Path, PathBuf};

use agents::claude_code::toolcall::{changes_checkout, pathless_writer};
use agents::worktree::{Before, Git};

fn git(dir: &Path, args: &[&str]) {
    let output = std::process::Command::new("git")
        .current_dir(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn put(dir: &Path, name: &str, text: &str) {
    let path = dir.join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// A clone on `main` of a bare origin, holding `keep.txt`, `old.txt` and `gone.txt`.
fn checkout() -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let root = std::fs::canonicalize(tmp.path()).unwrap();
    let (origin, work) = (root.join("origin.git"), root.join("work"));
    git(&root, &["init", "-q", "--bare", "-b", "main", "origin.git"]);
    git(
        &root,
        &["clone", "-q", &origin.display().to_string(), "work"],
    );
    for name in ["keep.txt", "old.txt", "gone.txt"] {
        put(&work, name, &format!("seed of {name}\n"));
    }
    git(&work, &["add", "-A"]);
    git(&work, &["commit", "-q", "-m", "seed"]);
    git(&work, &["push", "-q", "-u", "origin", "main"]);
    git(&work, &["remote", "set-head", "origin", "main"]);
    (tmp, work)
}

/// What the Rail lists for an Agent started in `work` whose call changed things through `act`.
fn owned_by(work: &Path, act: impl FnOnce()) -> Vec<String> {
    let git_reads = Git::from_env();
    let before = git_reads.list_before(work, &[]);
    act();
    owned_after(&git_reads, work, &before, &[])
}

fn owned_after(reads: &Git, work: &Path, before: &Before, edits: &[String]) -> Vec<String> {
    let mut edits = edits.to_vec();
    edits.extend(reads.changed_since(before));
    reads
        .owned_groups_since(work, &edits, &before.starts)
        .iter()
        .flat_map(|group| group.files.iter().map(|file| file.path.clone()))
        .collect()
}

#[test]
fn osw1_a_shell_call_owns_the_files_it_created_edited_moved_and_deleted() {
    assert!(changes_checkout("Bash") && pathless_writer("Bash"));
    assert!(changes_checkout("REPL") && pathless_writer("REPL"));
    let (_tmp, work) = checkout();
    let reads = Git::from_env();
    let before = reads.list_before(&work, &[]);
    {
        put(&work, "made.txt", "new\n");
        put(&work, "keep.txt", "edited\n");
        git(&work, &["mv", "old.txt", "moved.txt"]);
        std::fs::remove_file(work.join("gone.txt")).unwrap();
    }
    let owned = reads.changed_since(&before);
    assert!(
        owned.iter().any(|path| path.ends_with("/old.txt")),
        "{owned:?}"
    );
    // The Rail lists a move as one file that names where it came from.
    assert_eq!(
        owned_after(&reads, &work, &before, &[]),
        ["gone.txt", "keep.txt", "made.txt", "moved.txt"]
    );
}

#[test]
fn osw1_a_commit_made_by_the_call_on_main_still_lists_its_files_against_the_remote_main() {
    let (_tmp, work) = checkout();
    let listed = owned_by(&work, || {
        put(&work, "keep.txt", "edited\n");
        git(&work, &["commit", "-q", "-am", "on main"]);
    });
    assert_eq!(listed, ["keep.txt"]);
}

#[test]
fn osw1_a_file_the_call_left_alone_is_not_owned() {
    let (_tmp, work) = checkout();
    put(&work, "other.txt", "the user changed it before the call\n");
    let reads = Git::from_env();
    let before = reads.list_before(&work, &[]);
    put(&work, "keep.txt", "edited by the call\n");
    assert_eq!(
        reads.changed_since(&before),
        [work.join("keep.txt").display().to_string()]
    );
}

#[test]
fn osw2_a_cd_during_the_session_changes_no_owned_file() {
    let (_tmp, work) = checkout();
    let (_elsewhere, outside) = checkout();
    put(&work, "sub/deep.txt", "x\n");
    let reads = Git::from_env();
    let first = reads.list_before(&work, &[]);
    put(&work, "keep.txt", "edited\n");
    let edits = reads.changed_since(&first);
    // A later call ran in a subfolder, then in a repository outside the Project: the start
    // folder, never the call's working directory, names the checkout read.
    let second = reads.list_before(&work, &edits);
    put(&work, "sub/deep.txt", "y\n");
    put(&outside, "keep.txt", "elsewhere\n");
    let listed = owned_after(&reads, &work, &second, &edits);
    assert_eq!(listed, ["keep.txt", "sub/deep.txt"]);
}

#[test]
fn osw2_a_finished_pathless_call_asks_for_a_new_count() {
    for tool in ["Bash", "REPL"] {
        assert!(changes_checkout(tool), "{tool}");
        let finished = serde_json::json!({
            "hook_event_name": "PostToolUse",
            "tool_name": tool,
            "tool_input": { "command": "sed -i s/a/b/ x" },
        });
        assert_eq!(agents::claude_code::toolcall::written_path(&finished), None);
    }
}
