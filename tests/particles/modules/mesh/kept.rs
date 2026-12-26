//! What an emitter keeps of its sampled mesh between ticks: the area table is kept while the
//! proportions hold, and `Component.Set` of another shape forgets it.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use glam::{Quat, Vec3};
use mlua::Lua;
use rusty::components::particle::AreaTable;
use rusty::scene::Scene;
use rusty::script::api::bind;

use super::{emit, scene};

fn table(scene: &Scene, id: u32) -> Arc<AreaTable> {
    scene
        .world
        .particles(id)
        .unwrap()
        .runtime
        .surface
        .clone()
        .unwrap()
}

#[test]
fn a_turning_parent_keeps_the_table_of_a_target_whose_scale_holds() {
    let (mut scene, id, target) = scene();
    let root = scene.add_entity("Root".to_string());
    scene.set_parent(target, Some(root)).unwrap();
    emit(&mut scene, id, 1);
    let built = table(&scene, id);
    let axis = Vec3::new(1.0, 2.0, 3.0).normalize();
    for tick in 1..=600 {
        let turn = Quat::from_axis_angle(axis, tick as f32 * 0.05);
        scene.world.transform_mut(root).unwrap().rotation = turn;
        emit(&mut scene, id, 1);
        assert!(Arc::ptr_eq(&built, &table(&scene, id)), "rebuilt at {tick}");
    }
}

#[test]
fn a_component_set_of_another_shape_forgets_the_sampled_mesh() {
    let (mut scene, id, _) = scene();
    let bare = scene.add_entity("Bare".to_string());
    emit(&mut scene, id, 4);
    // As after a warning, which the next shape's mesh must be able to give again.
    scene
        .world
        .particles_mut(id)
        .unwrap()
        .runtime
        .surface_warned = true;
    let scene = Rc::new(RefCell::new(scene));
    let lua = Lua::new();
    rusty::script::api::component::register(&lua, bind(&lua, &scene)).unwrap();
    let set = |table: String| {
        let call = format!(r#"Component.Set({id}, "Particles", {table})"#);
        lua.load(call).exec().unwrap();
    };
    set("{ rate = 0, seed = 1 }".to_string());
    let held = scene.borrow().world.particles(id).unwrap().clone().runtime;
    assert!(
        held.surface.is_some() && held.surface_warned,
        "the shape stands"
    );
    set(format!("{{ shape = {{ Mesh = {{ target = {bare} }} }} }}"));
    let mut scene = scene.borrow_mut();
    assert!(!scene.world.particles(id).unwrap().runtime.surface_warned);
    assert_eq!(emit(&mut scene, id, 3), [Vec3::ZERO; 3], "the point");
}
