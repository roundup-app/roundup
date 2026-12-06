//! CB8787: the Daemon counts the CPU it uses.
use std::time::{Duration, Instant};

fn row(name: &str) -> contracts::BusyRow {
    rpc::busy::snapshot()
        .into_iter()
        .find(|row| row.name == name)
        .unwrap()
}

fn spin(cpu: Duration) {
    let began = Instant::now();
    while began.elapsed() < cpu {
        std::hint::black_box(0);
    }
}

#[test]
fn cb8787a_a_spinning_pass_shows_its_cpu_and_a_sleeping_pass_shows_none() {
    let pass = rpc::busy::pass("cb8787a_spin");
    spin(Duration::from_millis(50));
    drop(pass);
    let pass = rpc::busy::pass("cb8787a_sleep");
    std::thread::sleep(Duration::from_millis(50));
    drop(pass);
    let (spun, slept) = (row("cb8787a_spin"), row("cb8787a_sleep"));
    assert!(spun.cpu_ms >= 40.0, "{spun:?}");
    assert!(slept.cpu_ms < 5.0 && slept.wall_ms >= 50.0, "{slept:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cb8787a_a_method_counts_each_stretch_on_the_thread_that_ran_it() {
    rpc::busy::method_scope("cb8787a_method", async {
        spin(Duration::from_millis(25));
        tokio::time::sleep(Duration::from_millis(20)).await;
        spin(Duration::from_millis(25));
    })
    .await;
    let got = row("cb8787a_method");
    assert!(got.cpu_ms >= 40.0 && got.wall_ms >= 70.0, "{got:?}");
}

mod scaling {
    //! CB8787f: a periodic pass over an unchanged store costs the same at 100x the store.
    use std::sync::Arc;

    use crate::facts::Facts;
    use crate::oc8734_tests::{Fixture, allocated, fixture_of};
    use crate::workstream_state::Tell;

    /// One tick over an unchanged store: the reads it makes and the bytes it allocates.
    type Tick = fn(Arc<Fixture>) -> (usize, u64);

    fn digest(f: Arc<Fixture>) -> (usize, u64) {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let (mut facts, mut last) = (Facts::default(), None);
        runtime.block_on(f.digest(&mut facts, &mut last));
        let before = f.read_count();
        let bytes = allocated(f.digest(&mut facts, &mut last));
        (f.read_count() - before, bytes)
    }

    fn tell(f: Arc<Fixture>) -> (usize, u64) {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let (tell, mut last) = (Tell::default(), None);
        runtime.block_on(f.state(&tell, &mut last));
        let before = f.read_count();
        let bytes = allocated(f.state(&tell, &mut last));
        (f.read_count() - before, bytes)
    }

    /// Each pass `daemon.busy` names, with the tick that guards it.
    const GUARDED: &[(&str, Tick)] = &[("push_once", digest), ("tell_changes", tell)];

    /// Passes whose tick no test drives yet: each is a debt, and a pass absent from both lists fails.
    const UNGUARDED: &[&str] = &[
        "ci_tap",
        "github_poll",
        "lease_tick",
        "machines_list",
        "program_status_due",
        "push_flush",
        "resume_turn",
        "sweep",
    ];

    #[test]
    fn cb8787f_a_tick_costs_the_same_at_100x_the_store() {
        for (name, tick) in GUARDED {
            let (small_reads, small) = tick(Arc::new(fixture_of(10, 50, 10)));
            let (big_reads, big) = tick(Arc::new(fixture_of(100, 5_000, 1_000)));
            assert_eq!(small_reads, big_reads, "{name} reads more at 100x");
            assert!(big < 1_000_000, "{name} allocated {big} bytes at 100x");
            assert!(
                big.abs_diff(small) * 10 <= small.max(1),
                "{name} allocated {small} bytes at 1x and {big} at 100x"
            );
        }
    }

    #[test]
    fn cb8787f_every_listed_pass_has_a_scaling_guard() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut named = std::collections::BTreeSet::new();
        for krate in [env!("CARGO_PKG_NAME"), "messages"] {
            let mut dirs = vec![root.join(krate).join("src")];
            while let Some(dir) = dirs.pop() {
                for entry in std::fs::read_dir(dir).unwrap().flatten() {
                    let path = entry.path();
                    if path.is_dir() {
                        dirs.push(path);
                    } else if path.extension().is_some_and(|e| e == "rs") {
                        let text = std::fs::read_to_string(&path).unwrap();
                        for part in text.split("busy::pass(\"").skip(1) {
                            if let Some((name, _)) = part.split_once('"')
                                && !name.starts_with("cb8787")
                            {
                                named.insert(name.to_owned());
                            }
                        }
                    }
                }
            }
        }
        let listed: std::collections::BTreeSet<String> = GUARDED
            .iter()
            .map(|(name, _)| *name)
            .chain(UNGUARDED.iter().copied())
            .map(str::to_owned)
            .collect();
        assert_eq!(
            named, listed,
            "a pass is named in the source or the guards only"
        );
    }
}
