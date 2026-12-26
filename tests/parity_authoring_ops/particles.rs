//! `Particles.*` bindings vs `authoring::particles`.

use std::cell::RefCell;
use std::rc::Rc;

use mlua::Lua;
use rusty::components::particle::EmitShape;
use rusty::components::ParticleEmitterComponent;
use rusty::edit::authoring::particles as particle_ops;
use rusty::scene::Scene;
use rusty::script::api::bind;

/// Attach a default emitter to a fresh entity; returns its id.
fn entity_with_emitter(scene: &mut Scene, name: &str) -> u32 {
    let id = scene.add_entity(name.to_string());
    scene
        .world
        .set_particles(id, Some(ParticleEmitterComponent::default()));
    id
}

#[test]
fn particles_api_and_shared_op_converge() -> Result<(), Box<dyn std::error::Error>> {
    // The Particles field-write bindings are `SetActive` and `SetRate` (with its `≥ 0`
    // clamp); both share the ops the card calls.
    let scene = Rc::new(RefCell::new(Scene::new()));
    let via_lua = entity_with_emitter(&mut scene.borrow_mut(), "ViaLua");
    let via_op = entity_with_emitter(&mut scene.borrow_mut(), "ViaOp");

    let lua = Lua::new();
    rusty::script::api::particle::register(&lua, bind(&lua, &scene)).unwrap();
    lua.load(format!(
        r#"
        Particles.SetActive({via_lua}, false)
        Particles.SetRate({via_lua}, -5.0)
    "#
    ))
    .exec()
    .unwrap();

    {
        let mut sc = scene.borrow_mut();
        let mut e = sc.world.particles_mut(via_op).unwrap();
        particle_ops::set_active(&mut e, false);
        particle_ops::set_rate(&mut e, -5.0);
    }

    let sc = scene.borrow();
    let a = sc.world.particles(via_lua).unwrap().clone();
    let b = sc.world.particles(via_op).unwrap().clone();
    assert_eq!(a.active, b.active);
    assert_eq!(a.rate, b.rate);
    assert_eq!(a.rate, 0.0, "single-sourced clamp");
    Ok(())
}

#[test]
fn a_partial_forces_table_keeps_the_rest_and_refuses_a_misspelled_key() {
    let scene = Rc::new(RefCell::new(Scene::new()));
    let id = entity_with_emitter(&mut scene.borrow_mut(), "Smoke");
    let lua = Lua::new();
    rusty::script::api::component::register(&lua, bind(&lua, &scene)).unwrap();
    lua.load(format!(
        r#"
        Component.Set({id}, "Particles", {{ forces = {{ vortex = {{ strength = 2 }},
            attract = {{ strength = 3 }}, noise = {{ frequency = 3 }} }} }})
        Component.Set({id}, "Particles", {{ forces = {{ noise = {{ strength = 2 }} }} }})
    "#
    ))
    .exec()
    .unwrap();
    let misspelled = lua.load(format!(
        r#"Component.Set({id}, "Particles", {{ forces = {{ noise = {{ strenght = 9 }} }} }})"#
    ));
    let error = misspelled.exec().expect_err("an unknown key").to_string();
    assert!(error.contains("strenght"), "{error}");
    let f = scene.borrow().world.particles(id).unwrap().forces.clone();
    assert_eq!((f.noise.strength, f.noise.frequency), (2.0, 3.0));
    assert_eq!((f.vortex.strength, f.attract.strength), (2.0, 3.0));
}

#[test]
fn a_mesh_shape_table_names_its_target_and_refuses_a_misspelled_key() {
    let scene = Rc::new(RefCell::new(Scene::new()));
    let id = entity_with_emitter(&mut scene.borrow_mut(), "Fire");
    let body = scene.borrow_mut().add_entity("Body".to_string());
    let lua = Lua::new();
    rusty::script::api::component::register(&lua, bind(&lua, &scene)).unwrap();
    let set = |shape: String| {
        let line = format!(r#"Component.Set({id}, "Particles", {{ shape = {shape} }})"#);
        lua.load(line).exec()
    };
    set(format!("{{ Mesh = {{ target = {body} }} }}")).unwrap();
    let error = set("{ Mesh = { targe = 1 } }".into()).expect_err("an unknown key");
    assert!(error.to_string().contains("targe"), "{error}");
    let want = EmitShape::Mesh {
        target: Some(body),
        external: true,
    };
    assert_eq!(scene.borrow().world.particles(id).unwrap().shape, want);
}
