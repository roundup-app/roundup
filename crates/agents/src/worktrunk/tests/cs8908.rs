//! CS8908: an idle Daemon starts no child, and one edit starts one `git status`.
use super::*;

/// Lets background threads finish while the paused clock moves a second per turn.
async fn spin(real: Duration) {
    let end = Instant::now() + real;
    while Instant::now() < end {
        tokio::time::advance(Duration::from_secs(1)).await;
        tokio::task::yield_now().await;
    }
}

fn spawn_calls() -> u64 {
    rpc::busy::snapshot()
        .iter()
        .filter(|row| row.kind == contracts::BusyKind::Spawn)
        .map(|row| row.calls)
        .sum()
}

async fn settled_ten_worktrees() -> (
    Vec<tempfile::TempDir>,
    Arc<crate::Shared>,
    crate::Agents,
    Vec<String>,
) {
    let repo = repository();
    let (data, _bus, mut shared) = crate::store::tests::shared_over_temp_dir(Arc::new(|| 0));
    let fixture_dir = tempfile::tempdir().unwrap();
    let command = executable(
        fixture_dir.path(),
        "printf '%s' '{\"schema\":2,\"repo\":{},\"collected\":{\"ci\":false,\"summary\":false},\"items\":[]}'",
    );
    {
        let shared = Arc::get_mut(&mut shared).unwrap();
        shared.project_dir = repo.path().to_owned();
        shared.worktrunk.executable = command;
    }
    let mut shared = Arc::try_unwrap(shared).ok().unwrap();
    let shared = Arc::new_cyclic(|me| {
        shared.me = me.clone();
        shared
    });
    let mut ids = Vec::new();
    for index in 0..10 {
        let path = fixture_dir.path().join(format!("tree-{index}"));
        let branch = format!("branch-{index}");
        git(
            repo.path(),
            &["worktree", "add", "-b", &branch, path.to_str().unwrap()],
        );
        let node = shared
            .rail()
            .insert(contracts::agent::NodeKind::Agent, "fixture", None, None)
            .unwrap();
        shared
            .rail()
            .set_worktree(
                crate::rail::agent_id(&node.id).unwrap(),
                &contracts::agent::Worktree {
                    path: path.to_string_lossy().into_owned(),
                    branch,
                    base: "main".into(),
                    adopted: false,
                },
            )
            .unwrap();
        ids.push(node.id.clone());
    }
    let agents = crate::store::tests::owner_agents(shared.clone(), data.path());
    for id in &ids {
        agents.worktree_state(id, false).await.unwrap();
    }
    let deadline = Instant::now() + TIMEOUT;
    while shared
        .worktrunk
        .state
        .lock()
        .unwrap()
        .lanes
        .iter()
        .any(|lane| lane.running)
    {
        assert!(Instant::now() < deadline, "collectors did not finish");
        tokio::task::yield_now().await;
    }
    spin(Duration::from_millis(1000)).await;
    (vec![repo, data, fixture_dir], shared, agents, ids)
}

#[tokio::test(start_paused = true)]
async fn cs8908c_ten_idle_worktrees_start_no_child_in_300_s() {
    let (_dirs, _shared, agents, ids) = settled_ten_worktrees().await;
    let before = spawn_calls();
    for _ in 0..30 {
        tokio::time::advance(Duration::from_secs(10)).await;
        for id in &ids {
            agents.worktree_state(id, false).await.unwrap();
        }
    }
    let rows: Vec<_> = rpc::busy::snapshot()
        .into_iter()
        .filter(|r| r.kind == contracts::BusyKind::Spawn)
        .map(|r| (r.name, r.calls))
        .collect();
    assert_eq!(spawn_calls(), before, "{rows:?}");
}

fn status_calls() -> u64 {
    rpc::busy::snapshot()
        .iter()
        .filter(|row| row.kind == contracts::BusyKind::Spawn && row.name == "git status")
        .map(|row| row.calls)
        .sum()
}

#[tokio::test(start_paused = true)]
async fn cs8908e_one_edit_starts_no_git_status_for_any_worktree() {
    let (_dirs, shared, agents, ids) = settled_ten_worktrees().await;
    let before = status_calls();
    let record = shared.node(&ids[0]).unwrap().worktree().unwrap();
    std::fs::write(Path::new(&record.path).join("edited"), "x").unwrap();
    spin(Duration::from_millis(1000)).await;
    assert!(agents.worktree_state(&ids[0], false).await.unwrap().dirty);
    // WF8928a: the edit folds in process, so no Worktree starts a `git status`.
    assert_eq!(status_calls() - before, 0);
}
