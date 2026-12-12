use glam::Vec3;

use super::super::super::session::Session;
use rusty_scene::lighting::out_of_date::BakedInputs;

/// A session holding one static wall, baked as it stands.
fn baked() -> (Session, u32) {
    let s = Session::new("").expect("an empty session boots");
    let wall = {
        let scene = s.world().scene();
        let mut scene = scene.borrow_mut();
        let wall = rusty_scene::test_levels::block(&mut scene, "Wall", Vec3::ZERO, Vec3::ONE);
        let inputs = BakedInputs::of(&scene, &scene.lighting_settings.lightmaps);
        scene.lightmaps.inputs = inputs;
        wall
    };
    (s, wall)
}

#[test]
fn is_out_of_date_reads_false_then_names_each_change() {
    let (s, _) = baked();
    assert_eq!(s.eval("return Lighting.IsOutOfDate()").unwrap(), "false");
    s.eval("Lighting.SetSettings{ texelsPerUnit = 12 }")
        .unwrap();
    let read =
        "local c = Lighting.IsOutOfDate()[1] return c.kind .. ' ' .. c.name .. ' ' .. c.what";
    assert_eq!(s.eval(read).unwrap(), "setting texelsPerUnit 8 → 12");
}

#[test]
fn an_edit_frame_says_it_in_the_console_once() {
    rusty_logging::init_for_tests();
    let (mut s, wall) = baked();
    s.take_warnings();
    let scene = s.world().scene();
    scene
        .borrow_mut()
        .world
        .transform_mut(wall)
        .unwrap()
        .position
        .y = 4.0;
    (0..3).for_each(|_| drop(s.command("local _ = 1")));
    let warnings = s.take_warnings();
    let said = warnings
        .iter()
        .filter(|w| w.contains("lighting is out of date (1 static mesh moved)"));
    assert_eq!(said.count(), 1, "once, not every frame: {warnings:?}");
    let read =
        "local c = Lighting.IsOutOfDate()[1] return c.kind .. ' ' .. c.name .. ' ' .. c.what";
    assert_eq!(s.eval(read).unwrap(), "mesh Wall moved");
}

#[test]
fn a_bake_records_what_it_read_and_its_own_arguments() {
    let s = Session::new("").expect("an empty session boots");
    let path = rusty_test_support::temp::dir()
        .join("out_of_date_bake")
        .join("level.scene");
    *s.world().script_manager().scene_path_cell().borrow_mut() =
        Some(path.to_string_lossy().into_owned());
    s.eval("Lighting.BakeLightmaps()").unwrap();
    assert_eq!(s.eval("return Lighting.IsOutOfDate()").unwrap(), "false");
    s.eval("Lighting.BakeLightmaps(2)").unwrap();
    let read = "local c = Lighting.IsOutOfDate()[1] return c.name .. ' ' .. c.what";
    assert_eq!(
        s.eval(read).unwrap(),
        "texelsPerUnit 2 → 8",
        "baked at 2, set to 8"
    );
    s.eval("Lighting.ClearLightmaps()").unwrap();
    assert_eq!(s.eval("return Lighting.IsOutOfDate()").unwrap(), "false");
}
