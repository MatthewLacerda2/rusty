//! `Animator.SetWarpTarget` / `ClearWarpTarget` through Lua: world-space numbers land on the
//! animator's runtime targets, yaw in degrees, and a non-finite number raises with no change.

use std::cell::RefCell;
use std::rc::Rc;

use glam::Vec3;
use mlua::Lua;
use rusty::components::WarpTarget;
use rusty::scene::Scene;
use rusty::script::api::bind;
use rusty::script::scripting::ConsoleLogs;

use super::{run, scene_with_animator};

fn target(scene: &Rc<RefCell<Scene>>, id: u32, name: &str) -> Option<WarpTarget> {
    let s = scene.borrow();
    let anim = s.world.animator(id).unwrap();
    let target = anim.warp_targets.get(name).cloned();
    target
}

#[test]
fn set_places_replaces_and_clear_removes_a_target() {
    let (scene, id) = scene_with_animator();
    let set = format!("Animator.SetWarpTarget({id}, 'Strike', 1, 2, 3)");
    assert_eq!(run(&scene, &set), "true");
    let t = target(&scene, id, "Strike").unwrap();
    assert_eq!((t.position, t.yaw), (Vec3::new(1.0, 2.0, 3.0), None));
    run(
        &scene,
        &format!("Animator.SetWarpTarget({id}, 'Strike', 4, 0, 5, 90)"),
    );
    let t = target(&scene, id, "Strike").unwrap();
    assert_eq!(t.position, Vec3::new(4.0, 0.0, 5.0));
    assert!(
        (t.yaw.unwrap() - std::f32::consts::FRAC_PI_2).abs() < 1e-6,
        "degrees in"
    );
    run(
        &scene,
        &format!("Animator.SetWarpTarget({id}, 'Vault', 0, 0, 0)"),
    );
    assert_eq!(
        run(&scene, &format!("Animator.ClearWarpTarget({id}, 'Strike')")),
        "true"
    );
    assert!(target(&scene, id, "Strike").is_none());
    assert!(target(&scene, id, "Vault").is_some(), "only the named one");
}

#[test]
fn non_finite_numbers_raise_and_change_nothing() {
    let (scene, id) = scene_with_animator();
    run(
        &scene,
        &format!("Animator.SetWarpTarget({id}, 'Strike', 1, 0, 1)"),
    );
    for bad in [
        "0/0, 0, 0",
        "1, math.huge, 0",
        "1, 0, -math.huge",
        "1, 0, 1, 0/0",
    ] {
        let call = format!("Animator.SetWarpTarget({id}, 'Strike', {bad})");
        let err = eval(&scene, &call).unwrap_err();
        assert!(err.contains("finite"), "{bad}: {err}");
    }
    let t = target(&scene, id, "Strike").unwrap();
    assert_eq!((t.position, t.yaw), (Vec3::new(1.0, 0.0, 1.0), None));
}

#[test]
fn a_missing_animator_answers_false() {
    let scene = Rc::new(RefCell::new(Scene::new()));
    let id = scene.borrow_mut().add_entity("Bare".to_string());
    let set = format!("Animator.SetWarpTarget({id}, 'Strike', 1, 0, 1)");
    assert_eq!(run(&scene, &set), "false");
    let clear = format!("Animator.ClearWarpTarget({id}, 'Strike')");
    assert_eq!(run(&scene, &clear), "false");
}

fn eval(scene: &Rc<RefCell<Scene>>, script: &str) -> Result<(), String> {
    let console = Rc::new(RefCell::new(ConsoleLogs::new()));
    let lua = Lua::new();
    crate::lua::attempt(|| {
        rusty::script::api::animator::register(&lua, bind(&lua, scene), bind(&lua, &console))
            .unwrap();
        lua.load(script).exec()
    })
    .map_err(|e| e.to_string())
}
