use super::super::super::session::Session;

use rusty_scene::create::{create_entity, Primitive};
use rusty_scene::Scene;

/// One box cut into a world, under `target/`: a manifest is read inside the project.
fn world(name: &str) -> String {
    let dir = std::path::Path::new("target/stand-in-lua").join(name);
    if dir.is_dir() {
        std::fs::remove_dir_all(&dir).unwrap();
    }
    std::fs::create_dir_all(&dir).unwrap();
    let mut scene = Scene::new();
    let id = create_entity(&mut scene, "Box", Some(Primitive::Box));
    scene.world.set_static(id, true);
    let path = dir.join("city.scene").to_string_lossy().into_owned();
    rusty_edit::save_to_file(&scene, &path).unwrap();
    let cell = glam::Vec3::splat(10.0);
    rusty_edit::split::split_scene(&path, cell)
        .unwrap()
        .manifest
}

#[test]
fn the_script_bakes_a_world_and_is_told_how_many_it_wrote() {
    let manifest = world("bakes");
    let mut s = Session::new("").expect("an empty session boots");
    for options in ["", ", {}", ", {budget = 1, atlas = 33}", ", {budget = 0}"] {
        let line = format!("Editor.BakeStandIns({manifest:?}{options})");
        assert_eq!(s.command(&line).unwrap(), "1", "{options}");
    }
}

#[test]
fn what_a_script_can_get_wrong_is_an_error_that_writes_nothing() {
    let manifest = world("refused");
    let written = std::fs::read_to_string(&manifest).unwrap();
    let mut s = Session::new("").expect("an empty session boots");
    for (options, why) in [
        ("{budget = -0.1}", "budget must be"),
        ("{budget = 2}", "budget must be"),
        ("{budget = 0/0}", "budget must be"),
        ("{budget = 'all'}", "budget must be"),
        ("{atlas = 16}", "atlas must be"),
        ("{atlas = 8192}", "atlas must be"),
        ("{atlas = 64.5}", "atlas must be"),
        ("{atlsa = 64}", "unknown option"),
        ("{0.5}", "unknown option"),
    ] {
        let line = format!("Editor.BakeStandIns({manifest:?}, {options})");
        let refused = s.command(&line).unwrap_err();
        assert!(
            refused.contains("Editor.BakeStandIns") && refused.contains(why),
            "{options}: {refused}"
        );
    }
    let refused = s
        .command("Editor.BakeStandIns('nowhere.world.json')")
        .unwrap_err();
    assert!(refused.contains("nowhere.world.json"), "{refused}");
    assert_eq!(std::fs::read_to_string(&manifest).unwrap(), written);
    let hlod = manifest.replace("city.world.json", "city_0_0_0.scene.hlod");
    assert!(!std::path::Path::new(&hlod).exists(), "{hlod}");
}

#[test]
fn the_options_are_the_bake_s_settings() {
    let lua = mlua::Lua::new();
    let options = lua
        .load("return {budget = 0.5, atlas = 512}")
        .eval()
        .unwrap();
    let set = super::settings_of(Some(options)).unwrap();
    assert_eq!((set.triangle_share, set.atlas_edge), (0.5, 512));
    let unset = super::settings_of(None).unwrap();
    assert_eq!(unset, Default::default());
}
