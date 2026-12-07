//! WL8772a: where a new Worktree goes.

use super::*;

#[test]
fn wl8772a_path_shape_names_the_project_and_its_path_hash() {
    let data = tempfile::tempdir().unwrap();
    let (one, two) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let git = Git::with_path("").with_worktree_root(data.path().join("worktrees"));
    let (a, b) = (
        git.worktree_path(one.path(), "1"),
        git.worktree_path(two.path(), "1"),
    );
    assert_ne!(a.parent(), b.parent());
    assert!(a.starts_with(data.path().join("worktrees")));
    assert!(!a.starts_with(one.path()));
    assert_eq!(a.file_name().unwrap(), "agent-1");
    let hash = a
        .parent()
        .unwrap()
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    assert_eq!(hash.rsplit('-').next().unwrap().len(), 8);
    let unset = Git::with_path("").worktree_path(one.path(), "1");
    assert_eq!(unset, one.path().join(".roundup/worktrees/agent-1"));
}
