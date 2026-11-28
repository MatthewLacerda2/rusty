//! Authoring several scene files: what Play/Stop, an unload and a save leave behind.

use super::fixture::world_at;
use super::scene_load_additive_tests::scenes;
use super::GameWorld;

fn eval(gw: &GameWorld, code: &str) -> String {
    gw.script_manager().eval(code).unwrap()
}

#[test]
fn a_play_time_unload_leaves_the_scene_as_clean_after_stop_as_before_play() {
    let [base, a, _] = scenes("authoring_play_unload");
    let (mut gw, _) = world_at(&base);
    gw.init_edit_runtime().unwrap();
    eval(&gw, &format!("Scene.Load('{a}', 'Additive')"));
    assert!(!rusty_edit::scenes::any_unsaved(&gw.scene().borrow()));
    gw.set_playing(true);
    gw.tick(1.0 / 60.0);
    eval(&gw, &format!("Scene.Unload('{a}')"));
    gw.tick(1.0 / 60.0);
    let gone = eval(&gw, "return tostring(Scene.FindEntityByName('A'))");
    assert_eq!(gone, "nil", "unloaded in Play");
    let kept = gw.scene().borrow().disk_text_at(&a).is_some();
    assert!(kept, "Play's unload leaves the file's record");
    gw.set_playing(false);
    gw.poll_transition();
    let scene = gw.scene().borrow();
    assert!(
        !rusty_edit::io::has_unsaved_edits(&scene, &a),
        "{a} reads as unsaved"
    );
    assert!(!rusty_edit::scenes::any_unsaved(&scene));
}

#[test]
fn an_edit_then_an_unload_in_one_line_still_marks_the_scene_unsaved() {
    let [base, a, _] = scenes("authoring_unload_mark");
    let (mut gw, _) = world_at(&base);
    gw.init_edit_runtime().unwrap();
    eval(&gw, &format!("Scene.Load('{a}', 'Additive')"));
    gw.scene().borrow_mut().take_edited();
    eval(
        &gw,
        &format!("Scene.SetName(Scene.FindEntityByName('Base'), 'Renamed'); Scene.Unload('{a}')"),
    );
    assert!(
        gw.scene().borrow_mut().take_edited(),
        "the rename is an edit"
    );
}

#[test]
fn scene_save_of_a_loaded_file_spelled_another_way_saves_that_scene() {
    let [base, a, _] = scenes("authoring_save_spelled");
    let (mut gw, _) = world_at(&base);
    gw.init_edit_runtime().unwrap();
    eval(&gw, &format!("Scene.Load('{a}', 'Additive')"));
    eval(&gw, "Scene.SetName(Scene.FindEntityByName('A'), 'Renamed')");
    let spelled = a.replace("a.scene", "./a.scene");
    assert_eq!(eval(&gw, &format!("return Scene.Save('{spelled}')")), a);
    let names = rusty_scene::read_scene_file(&a).unwrap().entities;
    assert!(names.iter().any(|e| e.name == "Renamed"));
    let base_names = rusty_scene::read_scene_file(&base).unwrap().entities;
    assert!(
        base_names.iter().all(|e| e.name != "Renamed"),
        "never the active over it"
    );
    assert_eq!(eval(&gw, "return Scene.GetActivePath()"), base);
}

#[test]
fn an_edit_mode_unload_from_the_console_is_no_undo_step() {
    let [base, a, _] = scenes("authoring_unload_undo");
    let before = std::fs::read_to_string(&base).unwrap();
    let (mut gw, _) = world_at(&base);
    gw.init_edit_runtime().unwrap();
    eval(&gw, &format!("Scene.Load('{a}', 'Additive')"));
    // The active scene's fog is A's; the unload brings the base's back.
    eval(&gw, &format!("Scene.SetActiveScene('{a}')"));
    eval(&gw, &format!("Scene.Unload('{a}')"));
    assert_eq!(gw.scene().borrow().undo_name(), None, "no level step");
    assert_eq!(gw.scene().borrow_mut().undo(), None);
    eval(&gw, "Scene.Save()");
    let after = std::fs::read_to_string(&base).unwrap();
    assert_eq!(after, before, "none of A's settings reach the base");
}

#[cfg(feature = "dev")]
#[test]
fn an_additive_load_or_a_new_scene_is_refused_while_a_bake_runs() {
    let [base, a, _] = scenes("authoring_busy");
    let (mut gw, _) = world_at(&base);
    gw.init_edit_runtime().unwrap();
    gw.scene().borrow_mut().lighting_bake_running = true;
    let fails = |code: String| gw.script_manager().eval(&code).unwrap_err();
    let load = fails(format!("Scene.Load('{a}', 'Additive')"));
    assert!(load.contains("a bake is running"), "{load}");
    let fresh = a.replace("a.scene", "fresh.scene");
    let new = fails(format!("Scene.New('{fresh}')"));
    assert!(new.contains("a bake is running"), "{new}");
    assert!(gw.scene().borrow().loaded.handles().is_empty());
}
