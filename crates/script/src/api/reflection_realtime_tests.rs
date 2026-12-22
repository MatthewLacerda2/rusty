use crate::api::bind;
use std::cell::RefCell;
use std::rc::Rc;

use super::*;
use rusty_scene::{ProbeMode, RefreshMode};

fn lua_with_probe() -> (Lua, Rc<RefCell<Scene>>) {
    let scene = Rc::new(RefCell::new(Scene::default()));
    let lua = Lua::new();
    register(&lua, bind(&lua, &scene)).unwrap();
    lua.load("Reflection.Add(0,0,0, 1,1,1)").exec().unwrap();
    (lua, scene)
}

#[test]
fn mode_and_refresh_mode_round_trip_in_any_case() {
    let (lua, scene) = lua_with_probe();
    let start: (String, String) = (lua
        .load("local p = Reflection.Get(0) return p.mode, p.refreshMode"))
    .eval()
    .unwrap();
    assert_eq!(start, ("Baked".into(), "EveryFrame".into()));
    lua.load("Reflection.Set(0, { mode = 'realtime', refreshMode = 'onawake' })")
        .exec()
        .unwrap();
    let read: (String, String) = (lua
        .load("local p = Reflection.Get(0) return p.mode, p.refreshMode"))
    .eval()
    .unwrap();
    assert_eq!(read, ("Realtime".into(), "OnAwake".into()));
    lua.load("Reflection.Set(0, Reflection.Get(0))")
        .exec()
        .unwrap();
    let p = &scene.borrow().reflection_probes.probes[0];
    assert_eq!(
        (p.mode, p.refresh_mode),
        (ProbeMode::Realtime, RefreshMode::OnAwake)
    );
}

#[test]
fn an_unknown_name_errors_with_the_list_and_changes_nothing() {
    let (lua, scene) = lua_with_probe();
    let err = lua
        .load("Reflection.Set(0, { mode = 'Live' })")
        .exec()
        .unwrap_err();
    assert!(
        err.to_string()
            .contains(r#"mode "Live": "Baked" or "Realtime""#),
        "{err}"
    );
    let err = (lua.load("Reflection.Set(0, { refreshMode = 'Sometimes' })"))
        .exec()
        .unwrap_err();
    let list = r#""OnAwake", "EveryFrame" or "ViaScripting""#;
    assert!(err.to_string().contains(list), "{err}");
    assert_eq!(
        scene.borrow().reflection_probes.probes[0].mode,
        ProbeMode::Baked
    );
}

#[test]
fn render_returns_an_id_only_for_a_realtime_probe() {
    let (lua, scene) = lua_with_probe();
    let baked: Option<u32> = lua.load("return Reflection.Render(0)").eval().unwrap();
    let past: Option<u32> = lua.load("return Reflection.Render(5)").eval().unwrap();
    assert_eq!((baked, past), (None, None));
    lua.load("Reflection.Set(0, { mode = 'Realtime', refreshMode = 'ViaScripting' })")
        .exec()
        .unwrap();
    let id: u32 = lua.load("return Reflection.Render(0)").eval().unwrap();
    let ask = format!("return Reflection.IsFinishedRendering({id})");
    assert!(
        !lua.load(&ask).eval::<bool>().unwrap(),
        "waits for the renderer"
    );
    scene.borrow().reflection_probes.renders.finish(0);
    assert!(
        lua.load(&ask).eval::<bool>().unwrap(),
        "the renderer rendered it"
    );
    let never: bool = (lua.load("return Reflection.IsFinishedRendering(99)"))
        .eval()
        .unwrap();
    assert!(!never, "an id never returned");
}

#[test]
fn time_slicing_and_fade_time_read_and_write_as_the_other_fields() {
    let (lua, _) = lua_with_probe();
    let read = "local p = Reflection.Get(0) return p.timeSlicing, p.fadeTime";
    let start: (String, f32) = lua.load(read).eval().unwrap();
    assert_eq!(start, ("AllFacesAtOnce".into(), 0.5));
    lua.load("Reflection.Set(0, { timeSlicing = 'individualfaces', fadeTime = 25 })")
        .exec()
        .unwrap();
    let set: (String, f32) = lua.load(read).eval().unwrap();
    assert_eq!(set, ("IndividualFaces".into(), 10.0));
    let err = (lua.load("Reflection.Set(0, { timeSlicing = 'Slow' })"))
        .exec()
        .unwrap_err();
    let list = r#""AllFacesAtOnce", "IndividualFaces" or "NoTimeSlicing""#;
    assert!(err.to_string().contains(list), "{err}");
}
