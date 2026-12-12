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
    let backup =
        rusty_edit::backups::write(&dir.join(rusty_edit::backups::DIR), Some(&scene), &text, 1)
            .unwrap();
    let mut s = Session::new("").expect("an empty session boots");
    let line = format!("Editor.RestoreBackup({:?})", backup.to_string_lossy());
    assert_eq!(run(&mut s, &line).unwrap(), scene);
    assert_eq!(std::fs::read_to_string(&scene).unwrap(), text);
    let bad = run(&mut s, "Editor.RestoreBackup('nowhere.scene')").unwrap_err();
    assert!(bad.contains("Editor.RestoreBackup"), "{bad}");
}

#[test]
fn dismissing_a_backup_ends_its_offer() {
    let dir = rusty_test_support::temp::dir();
    let backup =
        rusty_edit::backups::write(&dir.join(rusty_edit::backups::DIR), None, "{}", 1).unwrap();
    assert_eq!(
        rusty_edit::backups::offers(&dir.join(rusty_edit::backups::DIR)).len(),
        1
    );
    let mut s = Session::new("").expect("an empty session boots");
    let line = format!("Editor.DismissBackup({:?})", backup.to_string_lossy());
    run(&mut s, &line).unwrap();
    assert!(rusty_edit::backups::offers(&dir.join(rusty_edit::backups::DIR)).is_empty());
    let bad = run(&mut s, "Editor.DismissBackup('nowhere.scene')").unwrap_err();
    assert!(bad.contains("Editor.DismissBackup"), "{bad}");
}

#[test]
fn a_script_that_loads_an_untitled_backup_and_saves_it_ends_its_offer() {
    let dir = rusty_test_support::temp::dir();
    let backups = dir.join(rusty_edit::backups::DIR);
    let source = dir.join("source.scene").to_string_lossy().into_owned();
    rusty_edit::save_to_file(&rusty_scene::Scene::new(), &source).unwrap();
    let text = std::fs::read_to_string(&source).unwrap();
    // An earlier run's: this run's untitled save must not be what ends it.
    let backup = backups.join("untitled-424242").join("0000000000001.scene");
    std::fs::create_dir_all(backup.parent().unwrap()).unwrap();
    std::fs::write(&backup, text).unwrap();
    let mut s = Session::new("").expect("an empty session boots");
    run(
        &mut s,
        &format!("Scene.Load({:?})", backup.to_string_lossy()),
    )
    .unwrap();
    let saved = dir.join("level.scene").to_string_lossy().into_owned();
    run(&mut s, &format!("Scene.Save({saved:?})")).unwrap();
    assert!(rusty_edit::backups::offers(&backups).is_empty());
}
