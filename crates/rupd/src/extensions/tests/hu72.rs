//! HU72: an Extension's `skills/<name>/SKILL.md` is given as `<extension>:<name>` where the
//! Extension is on, and by none where it is off. No `claude`, no network.

use contracts::extension::SetOnParams;

use super::hu13::hum;
use super::with;

async fn set(fx: &super::Fx, on: bool) {
    let mut tick = tokio::time::interval(std::time::Duration::from_millis(50));
    let loading = loop {
        match fx.daemon.extensions.set_on(&SetOnParams {
            dir: "hum".into(),
            on,
        }) {
            Ok(loading) => break loading,
            Err(_) => {
                tick.tick().await;
            }
        }
    };
    loading.await.unwrap();
}

async fn with_skill() -> super::Fx {
    with(|root| {
        hum(root);
        let skill = super::extensions(root).join("hum/skills/hum");
        std::fs::create_dir_all(&skill).unwrap();
        std::fs::write(skill.join("SKILL.md"), "---\nname: hum\n---\n").unwrap();
        std::fs::create_dir_all(super::extensions(root).join("hum/skills/empty")).unwrap();
    })
    .await
}

#[tokio::test]
async fn hu72_an_extensions_skills_reach_agents_where_it_is_on() {
    let fx = with_skill().await;
    set(&fx, true).await;
    let skills = crate::extensions::skills::on_skills(&fx.daemon);
    let names: Vec<_> = skills.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["hum:hum"]);
    assert!(skills[0].1.join("SKILL.md").is_file());
}

#[tokio::test]
async fn hu72_an_extension_that_is_off_gives_no_skills() {
    let fx = with_skill().await;
    set(&fx, true).await;
    set(&fx, false).await;
    assert!(crate::extensions::skills::on_skills(&fx.daemon).is_empty());
}
