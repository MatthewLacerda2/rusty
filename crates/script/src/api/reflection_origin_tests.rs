//! A shifted World: scripts read and write a probe in World space, the probe stays authored.

use std::cell::RefCell;
use std::rc::Rc;

use glam::{IVec3, Vec3};

use super::*;
use crate::api::bind;

const AT: Vec3 = Vec3::new(30_000.0, 2.0, -500.0);

/// An entity and a probe at one authored point, the World shifted 29 steps along x.
fn shifted() -> (Rc<RefCell<Scene>>, u32, Lua) {
    let mut s = Scene::new();
    let id = s.add_entity("Marker".into());
    if let Some(mut t) = s.world.transform_mut(id) {
        t.position = AT;
    }
    s.reflection_probes.add(AT, Vec3::ONE);
    assert_ne!(s.shift_origin(IVec3::new(29, 0, 0)), Vec3::ZERO);
    let scene = Rc::new(RefCell::new(s));
    let lua = Lua::new();
    register(&lua, bind(&lua, &scene)).unwrap();
    (scene, id, lua)
}

fn world_of(scene: &RefCell<Scene>, id: u32) -> Vec3 {
    scene.borrow().world.transform(id).unwrap().position
}

#[test]
fn get_reads_a_probe_where_its_entity_stands() {
    let (scene, id, lua) = shifted();
    let (x, y, z): (f32, f32, f32) = lua
        .load("local p = Reflection.Get(0).position return p.x, p.y, p.z")
        .eval()
        .unwrap();
    assert_eq!(Vec3::new(x, y, z), world_of(&scene, id));
    let min_x: f32 = lua
        .load("return Reflection.Get(0).boxMin.x")
        .eval()
        .unwrap();
    assert_eq!(min_x, world_of(&scene, id).x - 1.0);
}

#[test]
fn set_and_the_placers_take_world_positions() {
    let (scene, id, lua) = shifted();
    let w = world_of(&scene, id);
    let set = format!(
        "Reflection.Set(0, {{ position = {{ x = {}, y = {}, z = {} }} }})",
        w.x, w.y, w.z
    );
    lua.load(set).exec().unwrap();
    assert_eq!(scene.borrow().reflection_probes.probes[0].position, AT);
    let edits = format!(
        "Reflection.Move(0, {x}, 0, 0) Reflection.SetBox(0, {x} - 1, 0, 0, {x} + 1, 1, 1)",
        x = w.x
    );
    lua.load(edits).exec().unwrap();
    let s = scene.borrow();
    let p = &s.reflection_probes.probes[0];
    assert_eq!(
        (p.position.x, p.box_min.x, p.box_max.x),
        (AT.x, AT.x - 1.0, AT.x + 1.0)
    );
    drop(s);
    let i: u32 = lua
        .load(format!("return Reflection.Add({}, 0, 0, 1, 1, 1)", w.x))
        .eval()
        .unwrap();
    assert_eq!(
        scene.borrow().reflection_probes.probes[i as usize]
            .position
            .x,
        AT.x
    );
}

#[test]
fn a_get_then_set_round_trip_moves_nothing() {
    let (scene, _, lua) = shifted();
    lua.load("Reflection.Set(0, Reflection.Get(0))")
        .exec()
        .unwrap();
    let p = &scene.borrow().reflection_probes.probes[0];
    assert_eq!(
        (p.position, p.box_min, p.box_max),
        (AT, AT - Vec3::ONE, AT + Vec3::ONE)
    );
}

#[test]
fn a_round_trip_keeps_a_position_that_does_not_convert_exactly() {
    let (scene, _, lua) = shifted();
    // x is shifted by -29696: `-500.31 - 29696 + 29696` lands one ulp off, so only
    // the guard that leaves an unchanged field alone keeps the stored bits.
    let odd = Vec3::new(-500.31, 2.7, -500.31);
    let (lo, hi) = (
        odd - Vec3::new(1.7, 0.0, 0.0),
        odd + Vec3::new(100.7, 0.0, 0.0),
    );
    let shift = Vec3::new(29_696.0, 0.0, 0.0);
    assert_ne!(
        odd - shift + shift,
        odd,
        "the fixture must not convert exactly"
    );
    {
        let mut s = scene.borrow_mut();
        let p = &mut s.reflection_probes.probes[0];
        (p.position, p.box_min, p.box_max) = (odd, lo, hi);
    }
    lua.load("Reflection.Set(0, Reflection.Get(0))")
        .exec()
        .unwrap();
    let p = &scene.borrow().reflection_probes.probes[0];
    assert_eq!(
        [p.position, p.box_min, p.box_max].map(|v| v.to_array()),
        [odd, lo, hi].map(|v| v.to_array())
    );
}
