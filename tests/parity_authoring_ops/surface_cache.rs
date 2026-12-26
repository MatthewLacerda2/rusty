//! `Graphics.*SurfaceCache*` quality knobs: what a script sets reads back, and one out of its range
//! is refused with the range, by the call and a component write alike; a scene file's is held.

use std::cell::RefCell;
use std::rc::Rc;

use mlua::Lua;
use rusty::components::{CameraComponent, SurfaceCache};
use rusty::core::settings::quality::EffectQuality;
use rusty::edit::authoring::fields::{find, hold_entity, Skip};
use rusty::edit::authoring::{default_post_processing, rendering::post_processing::surface_cache};
use rusty::scene::Scene;
use rusty::script::api::bind;

fn scene() -> (Scene, u32) {
    let mut scene = Scene::new();
    let id = scene.add_entity("Camera".to_string());
    scene.world.set_camera(id, Some(CameraComponent::default()));
    let volume = Some(default_post_processing());
    scene.world.set_post_processing(id, volume);
    (scene, id)
}

fn held(scene: &Scene, id: u32) -> SurfaceCache {
    scene.world.post_processing(id).unwrap().surface_cache
}

const SCRIPT: &str = r#"
assert(Graphics.GetSurfaceCacheQuality() == "Medium")
Graphics.SetSurfaceCacheQuality("custom")
Graphics.SetSurfaceCachePatchSize(0.25)
Graphics.SetSurfaceCacheRings(5)
Graphics.SetSurfaceCacheRays(6)
Graphics.SetSurfaceCacheResolutionDivisor(1)
local function refused(set, value, range)
    local ok, why = pcall(Graphics["SetSurfaceCache" .. set], value)
    why = tostring(why)
    assert(not ok and why:find("SetSurfaceCache" .. set, 1, true) and why:find(range, 1, true), why)
end
refused("PatchSize", 0.1, "from 0.25 to 2")
refused("PatchSize", 0 / 0, "from 0.25 to 2")
refused("Rings", 0, "from 1 to 6")
refused("Rays", 17, "from 1 to 16")
refused("Rays", 2.5, "a whole number from 1 to 16")
refused("ResolutionDivisor", -1, "from 1 to 4")
assert(Graphics.GetSurfaceCachePatchSize() == 0.25 and Graphics.GetSurfaceCacheRings() == 5)
assert(Graphics.GetSurfaceCacheRays() == 6 and Graphics.GetSurfaceCacheResolutionDivisor() == 1)
"#;

#[test]
fn a_script_reaches_every_knob_and_is_refused_with_the_range() {
    let (lua_scene, id) = scene();
    let lua_scene = Rc::new(RefCell::new(lua_scene));
    let (graphics, app) = (Rc::default(), Rc::default());
    let lua = Lua::new();
    crate::lua::attempt(|| {
        rusty::script::api::graphics::register(
            &lua,
            bind(&lua, &lua_scene),
            (
                bind(&lua, &graphics),
                rusty::script::api::ApiCell::default(),
            ),
            bind(&lua, &app),
        )
        .unwrap();
        lua.load(SCRIPT).exec()
    })
    .unwrap();
    let (mut op_scene, op_id) = scene();
    let mut vc = op_scene.world.post_processing_mut(op_id).unwrap();
    surface_cache::set_quality(&mut vc, EffectQuality::Custom);
    surface_cache::set_patch_size(&mut vc, 0.25).unwrap();
    surface_cache::set_rings(&mut vc, 5.0).unwrap();
    surface_cache::set_rays(&mut vc, 6.0).unwrap();
    surface_cache::set_resolution_divisor(&mut vc, 1.0).unwrap();
    drop(vc);
    assert_eq!(held(&lua_scene.borrow(), id), held(&op_scene, op_id));
}

#[test]
fn a_component_write_out_of_range_is_refused_whole_and_a_file_s_is_held() {
    let (mut scene, id) = scene();
    let kind = find("PostProcessing").unwrap();
    let mut write = |json: serde_json::Value| {
        let changes = json.as_object().unwrap();
        (kind.write)(&mut scene.world, id, changes, Skip::Held)
    };
    let why = write(serde_json::json!({"surface_cache": {"intensity": 2.0, "rays": -1}}));
    let why = why.unwrap_err();
    assert!(
        why.contains("rays -1") && why.contains("from 1 to 16"),
        "{why}"
    );
    write(serde_json::json!({"surface_cache": {"rings": 2}})).unwrap();
    let now = held(&scene, id);
    assert_eq!((now.intensity, now.rings, now.rays), (1.0, 2, 4));
    let file = r#"{"intensity": 9.0, "patch_size": 0.1, "rings": 99, "rays": 0}"#;
    let mut volume = default_post_processing();
    volume.surface_cache = serde_json::from_str(file).unwrap();
    scene.world.set_post_processing(id, Some(volume));
    hold_entity(&mut scene.world, id);
    let now = held(&scene, id);
    assert_eq!((now.intensity, now.patch_size), (4.0, 0.25));
    assert_eq!((now.rings, now.rays), (6, 1));
}
