//! What a loaded scene's `Start` makes is reachable at its first `Update`, as on entering Play.
use rusty_core::paths;
use rusty_scene::{Scene, ScriptComponent};

use super::fixture::{logs, world_at};

const DT: f32 = 1.0 / 60.0;

/// A scene whose one script builds a slider in `Start` and reads it in its first `Update`.
fn menu_scene(tag: &str) -> String {
    let dir = rusty_test_support::temp::dir().join(format!("rusty_2970_{tag}"));
    std::fs::create_dir_all(&dir).unwrap();
    let path = |name: &str| paths::to_slash(&dir.join(name));
    let part = path("part.lua");
    std::fs::write(&part, "return { Start = function(self) end }").unwrap();
    let menu = path("menu.lua");
    let code = format!(
        "local part, seen\nreturn {{\n\
         Start = function(id) part = Scene.CreateEntity('Part'); Scene.AddScript(part, '{part}') end,\n\
         Update = function(id) if not seen then seen = true; \
         print('wired ' .. tostring(Scene.GetScript(part, 'part') ~= nil)) end end,\n}}"
    );
    std::fs::write(&menu, code).unwrap();
    let mut scene = Scene::new();
    let id = scene.add_entity("Menu".to_string());
    *scene.world.scripts_mut(id).unwrap() = vec![ScriptComponent {
        path: menu,
        ..Default::default()
    }];
    let file = path("menu.scene");
    rusty_edit::save_to_file(&scene, &file).unwrap();
    file
}

#[test]
fn what_start_makes_is_there_at_the_first_update_on_play_and_after_a_load() {
    for mode in ["Single", "Additive"] {
        let scene = menu_scene(mode);
        let (mut gw, console) = world_at(&scene);
        gw.set_playing(true);
        gw.tick(DT);
        let load = format!("Scene.Load('{scene}', '{mode}')");
        gw.script_manager().eval(&load).unwrap();
        for _ in 0..3 {
            gw.tick(DT);
        }
        let log = logs(&console);
        let wired: Vec<&String> = log.iter().filter(|m| m.starts_with("wired")).collect();
        assert_eq!(wired, ["wired true", "wired true"], "{mode}: {log:?}");
    }
}
