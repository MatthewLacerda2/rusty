//! `Animator.SetBoneLength` / `GetBoneLength`: a factor finite and above 0 on a bone of the
//! skeleton; anything else is a Lua error that changes nothing.

use std::cell::RefCell;
use std::rc::Rc;

use glam::Vec3;
use rusty::components::AnimatorComponent;
use rusty::scene::Scene;

use super::run;
use crate::ragdoll::rig;

fn robot() -> (Rc<RefCell<Scene>>, u32) {
    let mut scene = Scene::new();
    let id = rig::character(&mut scene, Vec3::ZERO, false);
    scene
        .world
        .set_animator(id, Some(AnimatorComponent::default()));
    (Rc::new(RefCell::new(scene)), id)
}

#[test]
fn a_factor_is_set_and_read_back_by_bone() {
    let (scene, id) = robot();
    let get = format!("Animator.GetBoneLength({id}, 'mixamorig:LeftArm')");
    assert_eq!(run(&scene, &get), "1.0", "the default");
    run(
        &scene,
        &format!("Animator.SetBoneLength({id}, 'mixamorig:LeftArm', 1.25)"),
    );
    assert_eq!(run(&scene, &get), "1.25");
    assert_eq!(
        run(&scene, "Animator.GetBoneLength(999, 'x')"),
        "nil",
        "no animator"
    );
}

#[test]
fn a_bad_factor_or_bone_is_a_lua_error_that_changes_nothing() {
    let (scene, id) = robot();
    run(
        &scene,
        &format!("Animator.SetBoneLength({id}, 'mixamorig:LeftArm', 2)"),
    );
    for bad in ["0", "-1", "0/0", "1/0", "-1/0"] {
        let set = format!("pcall(Animator.SetBoneLength, {id}, 'mixamorig:LeftArm', {bad})");
        assert_eq!(run(&scene, &set), "false", "{bad} is refused");
    }
    let unknown = format!("pcall(Animator.SetBoneLength, {id}, 'Tail', 2)");
    assert_eq!(run(&scene, &unknown), "false", "a bone the skeleton lacks");
    let get = format!("Animator.GetBoneLength({id}, 'mixamorig:LeftArm')");
    assert_eq!(run(&scene, &get), "2.0");
    let a = scene.borrow().world.animator(id).unwrap().clone();
    assert_eq!(
        a.bone_lengths.iter().collect::<Vec<_>>(),
        [("mixamorig:LeftArm", 2.0)]
    );
}
