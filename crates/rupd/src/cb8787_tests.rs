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
