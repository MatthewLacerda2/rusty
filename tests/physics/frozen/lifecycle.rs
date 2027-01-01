//! A lock outlives what a body goes through: Stop, a save, a prefab override, an additive
//! scene, a floating-origin shift.

use glam::IVec3;
use rusty::dev::harness::Harness;

use super::*;
use crate::lifecycle::{Cell, Matrix};
use crate::play::eval;

const LOCKS: &str = "table.concat(Physics.GetConstraints(Scene.FindEntityByName('Body')), ' ')";

fn frozen_body(cell: &mut Cell) {
    let mut scene = cell.scene().borrow_mut();
    add_body(&mut scene, Vec3::Y, Vec3::ONE, (Y, Y));
}

#[test]
fn stop_restores_the_locks_a_script_changed() {
    Matrix::new(frozen_body)
        .during_play(|cell| {
            let id = "Scene.FindEntityByName('Body')";
            cell.run(&format!("Physics.SetConstraints({id}, 'FreezeAll')"))?;
            cell.run("Time.Step(3)").map(drop)
        })
        .check("the locks are the authored ones", |cell| {
            let now = cell.eval(LOCKS)?;
            match now == "FreezePositionY FreezeRotationY" {
                true => Ok(()),
                false => Err(now),
            }
        })
        .holds();
}

/// A run whose scene holds the frozen `Body`.
fn playing(dir: &str) -> Harness {
    let h = Harness::new(crate::temp::dir().join(dir), "");
    let scene = h.world.borrow().scene().clone();
    add_body(&mut scene.borrow_mut(), Vec3::Y, Vec3::ONE, (Y, Y));
    h
}

/// The document a save writes, taken in play after a script froze the body.
#[test]
fn a_document_written_in_play_keeps_the_locks() {
    let h = playing("frozen_document");
    h.step(1);
    let body = "Scene.FindEntityByName('Body')";
    eval(
        &h,
        &format!("Physics.SetConstraints({body}, 'FreezeRotation')"),
    );
    h.step(1);
    let document = rusty::edit::to_scene_data(&h.world.borrow().scene().borrow());
    let file = serde_json::to_string(&document).unwrap();
    let document = serde_json::from_str(&file).unwrap();
    let mut loaded = Scene::new();
    rusty::edit::apply_scene_data(&mut loaded, document);
    let id = loaded.find_entity_by_name("Body").unwrap();
    let rb = loaded.world.rigidbody(id).unwrap();
    assert_eq!((rb.freeze_position, rb.freeze_rotation), (NONE, ALL));
}

#[test]
fn a_prefab_override_and_an_additive_scene_keep_the_locks() {
    let h = playing("frozen_prefab");
    let file = |name: &str| {
        let path = crate::temp::dir().join("frozen_prefab").join(name);
        rusty::core::paths::to_slash(&path)
    };
    let mut other = Scene::new();
    let id = add_body(&mut other, Vec3::Y, Vec3::ONE, (NONE, ALL));
    other.world.set_name(id, "Other".to_string());
    rusty::edit::save_to_file(&other, &file("other.scene")).unwrap();

    h.step(1);
    let prefab = file("body.prefab");
    eval(&h, "body = Scene.FindEntityByName('Body')");
    eval(&h, &format!("Scene.SavePrefab(body, '{prefab}')"));
    eval(&h, &format!("copy = Scene.Instantiate('{prefab}')"));
    eval(&h, "Scene.SetName(copy, 'Copy')");
    eval(&h, "Physics.SetConstraints(copy, 'FreezePositionX')");
    let other = file("other.scene");
    eval(&h, &format!("Scene.Load('{other}', 'Additive')"));
    h.step(5);
    let list = eval(&h, "table.concat(Scene.ListPrefabOverrides(copy), ' ')");
    for field in ["freeze_position", "freeze_rotation"] {
        assert!(list.contains(field), "no override of {field}: {list}");
    }
    let locks = |name: &str| eval(&h, &LOCKS.replace("Body", name));
    assert_eq!(locks("Copy"), "FreezePositionX");
    assert_eq!(locks("Body"), "FreezePositionY FreezeRotationY");
    let all = "FreezeRotationX FreezeRotationY FreezeRotationZ";
    assert_eq!(locks("Other"), all);
}

#[test]
fn a_floating_origin_shift_moves_a_body_frozen_in_position() {
    let mut scene = Scene::new();
    let id = add_body(
        &mut scene,
        Vec3::new(5000.0, 3.0, 0.0),
        Vec3::ONE,
        (ALL, NONE),
    );
    let mut physics = PhysicsWorld::from_scene(&scene);
    run(&mut physics, &mut scene, 5);
    physics.prepare_shift(&mut scene);
    let by = scene.shift_origin(IVec3::new(5, 0, 0));
    physics.shift_origin(&mut scene, by);
    run(&mut physics, &mut scene, 30);
    assert!(at(&scene, id).abs_diff_eq(Vec3::new(-120.0, 3.0, 0.0), 1e-3));
}
