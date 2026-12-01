use super::mc78::Core;
use super::*;

const RUP: &str = "/home/m/.rupq/bin/rup";

fn remote_settings(s: &Setup, core: &Arc<Core>) -> Value {
    let argv = core.launch(core, s, Path::new("/srv/m/proj/work")).unwrap();
    let text = core.files.lock().unwrap()[Path::new(&argv[2])].clone();
    serde_json::from_str(&text).unwrap()
}

#[test]
fn mc79_remote_hooks_run_the_machines_rup() {
    let s = setup();
    let core = Core::on_m(&["/srv/m/proj/work"]);
    let settings = remote_settings(&s, &core);
    let mac = s.root.path().to_string_lossy().into_owned();
    let commands: Vec<&str> = settings["hooks"]
        .as_object()
        .unwrap()
        .values()
        .flat_map(|groups| groups.as_array().unwrap())
        .flat_map(|group| group["hooks"].as_array().unwrap())
        .map(|hook| hook["command"].as_str().unwrap())
        .collect();
    assert!(!commands.is_empty());
    for command in commands {
        assert!(command.contains(&format!("{RUP} ")), "{command}");
        assert!(!command.contains(&mac), "{command}");
    }
}

#[test]
fn mc79_the_remote_mcp_server_is_the_machines_rup() {
    let s = setup();
    let core = Core::on_m(&["/srv/m/proj/work"]);
    let argv = core
        .launch(&core, &s, Path::new("/srv/m/proj/work"))
        .unwrap();
    let at = argv.iter().position(|a| a == "--mcp-config").unwrap();
    let text = core.files.lock().unwrap()[Path::new(&argv[at + 1])].clone();
    let config: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(config["mcpServers"]["roundup"]["command"], RUP);
}

#[test]
fn mc79_a_remote_path_is_the_machines() {
    let s = setup();
    let core = Core::on_m(&["/srv/m/proj/work"]);
    let settings = remote_settings(&s, &core);
    assert_eq!(
        settings["env"]["PATH"],
        "/home/m/.rupq/bin:/home/m/.local/bin:/usr/bin"
    );
}

#[test]
fn mc79_a_local_launch_keeps_this_macs_rup() {
    let s = setup();
    let argv = s.prepare("7").unwrap();
    let settings: Value =
        serde_json::from_str(&std::fs::read_to_string(&argv[2]).unwrap()).unwrap();
    let rup = s.launcher().rup_dir().unwrap();
    let rup = rup.join("rup").to_string_lossy().into_owned();
    let hook = settings["hooks"]["Stop"][0]["hooks"][0]["command"]
        .as_str()
        .unwrap();
    assert!(hook.contains(&rup), "{hook}");
    assert!(
        settings["env"]["PATH"]
            .as_str()
            .unwrap()
            .starts_with(rup.trim_end_matches("/rup"))
    );
}

#[test]
fn mc79_a_machine_launch_needs_no_rup_file_on_this_mac() {
    let s = setup();
    std::fs::remove_file(&s.rup).unwrap();
    let core = Core::on_m(&["/srv/m/proj/work"]);
    assert!(
        core.launch(&core, &s, Path::new("/srv/m/proj/work"))
            .is_ok()
    );
}
