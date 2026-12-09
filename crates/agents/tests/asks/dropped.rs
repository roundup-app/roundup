use super::*;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn u8047f_a_drop_between_the_placement_check_and_the_store_write_wins() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = Harness::open(dir.path());
    let ask = h.send("tidy the docs").await;
    let call = h.calls.recv().await.unwrap();
    let id = ask["id"].clone();
    let ctx = Ctx {
        actor: h.ctx.actor.clone(),
        bus: h.ctx.bus.clone(),
        touches: h.ctx.touches.clone(),
    };
    let fired = Arc::new(AtomicBool::new(false));
    let seen = fired.clone();
    h.asks.before_store(move |asks| {
        seen.store(true, Ordering::SeqCst);
        tokio::task::block_in_place(|| {
            tokio::runtime::Handle::current().block_on(async {
                asks.call(
                    &ctx,
                    "ask.pick",
                    json!({"id":id,"part":0,"target":{"kind":"drop"}}),
                )
                .await
                .unwrap();
            });
        });
    });
    call.answer
        .send(vec![AskPart {
            project: None,
            text: "tidy the docs".into(),
            destination: Destination::Unclear {
                question: "Where?".into(),
                candidates: vec![],
            },
        }])
        .unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(fired.load(Ordering::SeqCst));
    let list = h.list().await;
    assert_eq!(list[0]["parts"].as_array().unwrap().len(), 1);
    assert_eq!(list[0]["parts"][0]["state"], "dropped");
    let tree = h
        .agents
        .call(&h.ctx, "rail.tree", Value::Null)
        .await
        .unwrap();
    assert_eq!(tree.as_array().unwrap().len(), 0);
}
