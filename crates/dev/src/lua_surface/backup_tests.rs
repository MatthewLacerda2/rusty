use super::super::super::session::Session;

fn run(s: &mut Session, line: &str) -> Result<String, String> {
    s.command(line)
}

#[test]
fn pruning_reads_on_until_switched_off() {
    let mut s = Session::new("").expect("an empty session boots");
    assert_eq!(run(&mut s, "Editor.GetBackupPruning()").unwrap(), "true");
    run(&mut s, "Editor.SetBackupPruning(false)").unwrap();
    assert_eq!(run(&mut s, "Editor.GetBackupPruning()").unwrap(), "false");
}

#[test]
fn restoring_a_backup_writes_it_into_its_scene_and_names_the_scene() {
    let dir = rusty_test_support::temp::dir();
    let scene = dir.join("a.scene").to_string_lossy().into_owned();
    let source = dir.join("source.scene").to_string_lossy().into_owned();
    rusty_edit::save_to_file(&rusty_scene::Scene::new(), &source).unwrap();
    let text = std::fs::read_to_string(&source).unwrap();
    std::fs::write(&scene, "{}").unwrap();
    let backup = rusty_edit::backups::write(&dir.join("b"), Some(&scene), &text, 1).unwrap();
    let mut s = Session::new("").expect("an empty session boots");
    let line = format!("Editor.RestoreBackup({:?})", backup.to_string_lossy());
    assert_eq!(run(&mut s, &line).unwrap(), scene);
    assert_eq!(std::fs::read_to_string(&scene).unwrap(), text);
    let bad = run(&mut s, "Editor.RestoreBackup('nowhere.scene')").unwrap_err();
    assert!(bad.contains("Editor.RestoreBackup"), "{bad}");
}
