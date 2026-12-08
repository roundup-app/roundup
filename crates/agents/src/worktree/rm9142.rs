//! RM9142d (`scenarios/removal-failure-cause.md`): a folder's delete never counts against the
//! Git budget.
use super::removal::ASIDE_PREFIX;
use super::*;
use std::os::unix::fs::PermissionsExt;
use std::time::Instant;

/// A `git` on `PATH` whose `worktree remove` of a folder still on disk takes 4 s, as git deleting
/// gigabytes of build output on a loaded Mac does; every other command is real git.
fn slow_delete_git(tools: &Path) -> Git {
    let real = String::from_utf8(
        rpc::busy::command("which")
            .arg("git")
            .output()
            .unwrap()
            .stdout,
    )
    .unwrap();
    let wrapper = tools.join("git");
    std::fs::write(
        &wrapper,
        format!(
            "#!/bin/sh\nfor last; do :; done\n\
             if [ \"$1 $2\" = \"worktree remove\" ] && [ -d \"$last\" ]; then sleep 4; fi\n\
             exec {} \"$@\"\n",
            real.trim()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut path = std::ffi::OsString::from(tools);
    path.push(":");
    path.push(std::env::var_os("PATH").unwrap());
    Git::with_path(path)
}

#[test]
fn rm9142d_a_folder_delete_never_counts_against_the_git_budget() {
    let tools = tempfile::tempdir().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let git = slow_delete_git(tools.path());
    for args in [
        vec!["init", "-q", "-b", "main"],
        vec!["config", "user.email", "rm@example.com"],
        vec!["config", "user.name", "RM"],
        vec!["commit", "-q", "--allow-empty", "-m", "RM"],
    ] {
        git.run(dir.path(), &args).unwrap();
    }
    let plan = git.plan(dir.path(), "big").unwrap();
    let worktree = git.provision(dir.path(), &plan).unwrap();
    let parent = worktree.path.parent().unwrap().to_owned();

    git.bounded().remove_landed(dir.path(), &worktree).unwrap();

    assert!(!worktree.path.exists());
    assert!(git.listed_at(dir.path(), &worktree.path).unwrap().is_none());
    let deadline = Instant::now() + Duration::from_secs(10);
    let left = || {
        std::fs::read_dir(&parent).unwrap().flatten().any(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .starts_with(ASIDE_PREFIX)
        })
    };
    while left() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(!left(), "the set-aside folder is deleted after the call");
}

#[test]
fn rm9142d_a_daemon_start_deletes_what_a_stopped_delete_left() {
    let (dir, data) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let git = Git::from_env().with_worktree_root(data.path().to_owned());
    let parent = git.worktree_parent(dir.path()).unwrap();
    let left = parent.join(format!("{ASIDE_PREFIX}1-0"));
    let kept = parent.join("agent-7");
    std::fs::create_dir_all(left.join("target")).unwrap();
    std::fs::create_dir_all(&kept).unwrap();

    assert!(git.delete_leftovers(dir.path()).is_empty());

    assert!(!left.exists());
    assert!(kept.exists());
}
