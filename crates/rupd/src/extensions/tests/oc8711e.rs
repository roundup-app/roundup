use std::collections::BTreeSet;

use super::super::Host;

#[test]
fn oc8711e_a_named_scan_reads_only_that_extension() {
    let dir = tempfile::tempdir().unwrap();
    for n in 0..1000 {
        let folder = dir.path().join(format!("x{n}"));
        std::fs::create_dir(&folder).unwrap();
        std::fs::write(folder.join("rup-extension.json"), "{}").unwrap();
    }
    let host = Host::new(dir.path().to_path_buf());
    let only = BTreeSet::from(["x7".to_owned(), "gone".to_owned()]);
    let found = host.discover_named(&only);
    assert_eq!(found.keys().collect::<Vec<_>>(), ["x7"]);
}
