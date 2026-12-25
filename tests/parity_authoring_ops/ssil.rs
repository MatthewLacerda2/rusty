//! `Graphics.*SsilBounces` vs `authoring::rendering::post_processing::ssil::set_bounces`:
//! a script's write is what its `Get` reads back, clamped to `1..=5`, and matches the shared op's.

use std::cell::RefCell;
use std::rc::Rc;

use mlua::Lua;
use rusty::components::{CameraComponent, PostProcessingComponent};
use rusty::edit::authoring::{default_post_processing, rendering::post_processing as vc_ops};
use rusty::scene::Scene;
use rusty::script::api::bind;

/// A camera with a volume under SSIL's defaults (3 bounces), and its id.
fn scene() -> (Scene, u32) {
    let mut scene = Scene::new();
    let id = scene.add_entity("Camera".to_string());
    scene.world.set_camera(id, Some(CameraComponent::default()));
    scene
        .world
        .set_post_processing(id, Some(default_post_processing()));
    (scene, id)
}

const SCRIPT: &str = r#"
assert(Graphics.GetSsilBounces() == 3, "three bounces by default")
Graphics.SetSsilBounces(0)
assert(Graphics.GetSsilBounces() == 1, "clamped up to 1")
Graphics.SetSsilBounces(9)
assert(Graphics.GetSsilBounces() == 5, "clamped down to 5")
Graphics.SetSsilBounces(4)
assert(Graphics.GetSsilBounces() == 4, "a value in range is kept")
"#;

fn apply_ops(vc: &mut PostProcessingComponent) {
    vc_ops::ssil::set_bounces(vc, 0);
    vc_ops::ssil::set_bounces(vc, 9);
    vc_ops::ssil::set_bounces(vc, 4);
}

#[test]
fn ssil_bounces_setter_clamps_round_trips_and_matches_the_shared_op() {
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
    apply_ops(&mut op_scene.world.post_processing_mut(op_id).unwrap());
    let ssil = |s: &Scene, id| s.world.post_processing(id).unwrap().ssil;
    let got = ssil(&lua_scene.borrow(), id);
    assert_eq!(format!("{got:?}"), format!("{:?}", ssil(&op_scene, op_id)));
    assert_eq!(got.bounces, 4);
}
