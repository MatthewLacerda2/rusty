//! The *Lights* module through the Lua surface and the play loop.

use std::cell::RefCell;
use std::rc::Rc;

use mlua::Lua;
use rusty::components::ParticleEmitterComponent;
use rusty::scene::Scene;
use rusty::script::api::bind;

use super::{play, step};

fn scene_with_emitter() -> (Scene, u32) {
    let mut scene = Scene::new();
    let id = scene.add_entity("Embers".to_string());
    let emitter = ParticleEmitterComponent::default();
    scene.world.set_particles(id, Some(emitter));
    (scene, id)
}

#[test]
fn set_lights_and_a_partial_table_keep_the_rest_and_a_misspelled_key_is_refused() {
    let (scene, id) = scene_with_emitter();
    let scene = Rc::new(RefCell::new(scene));
    let lua = Lua::new();
    rusty::script::api::component::register(&lua, bind(&lua, &scene)).unwrap();
    rusty::script::api::particle::register(&lua, bind(&lua, &scene)).unwrap();
    let run = |line: String| lua.load(line).exec();
    run(format!(
        "Particles.SetLights({id}, true, {{ ratio = 0.5, max_lights = 3, range = 20 }})"
    ))
    .unwrap();
    run(format!(
        r#"Component.Set({id}, "Particles", {{ lights = {{ intensity = 4 }} }})"#
    ))
    .unwrap();
    let held = |scene: &Rc<RefCell<Scene>>| scene.borrow().world.particles(id).unwrap().lights;
    let got = held(&scene);
    assert!(got.enabled);
    assert_eq!((got.ratio, got.max_lights), (0.5, 3));
    assert_eq!((got.intensity, got.range), (4.0, 20.0));

    run(format!("Particles.SetLights({id}, false)")).unwrap();
    let off = held(&scene);
    assert_eq!(
        (off.enabled, off.max_lights, off.intensity),
        (false, 3, 4.0)
    );

    let line = format!(r#"Component.Set({id}, "Particles", {{ lights = {{ rangee = 9 }} }})"#);
    let error = run(line).expect_err("an unknown key").to_string();
    assert!(error.contains("rangee"), "{error}");
}

#[test]
fn lit_particles_carry_their_light_through_play_until_they_die() {
    let (mut scene, id) = scene_with_emitter();
    {
        let mut emitter = scene.world.particles_mut(id).unwrap();
        emitter.lights.enabled = true;
        emitter.lights.max_lights = 4;
    }
    let world = play(scene, 30);
    let lights = || {
        let w = world.borrow();
        let scene = w.scene().borrow();
        let emitter = scene.world.particles(id).unwrap();
        emitter.particle_lights().collect::<Vec<_>>()
    };
    let before = lights();
    assert_eq!(before.len(), 4);
    step(&world, 10);
    let after = lights();
    assert!(
        after[0].position.y > before[0].position.y,
        "it moved with it"
    );
    step(&world, 120);
    assert_eq!(
        lights().len(),
        4,
        "newer births take the places of the dead"
    );
}
