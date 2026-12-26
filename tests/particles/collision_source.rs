//! `Particles.SetCollisionSource`: the name is read in any case, an unknown one is refused.

use std::cell::RefCell;
use std::rc::Rc;

use mlua::Lua;
use rusty::components::particle::{CollisionSource, ParticleEmitterComponent};
use rusty::scene::Scene;
use rusty::script::api::bind;

#[test]
fn a_collision_source_is_set_by_name_and_a_bad_one_is_refused() {
    let mut scene = Scene::new();
    let id = scene.add_entity("Emitter".to_string());
    let emitter = ParticleEmitterComponent::default();
    scene.world.set_particles(id, Some(emitter));
    let scene = Rc::new(RefCell::new(scene));
    let lua = Lua::new();
    let set = |name: &str| {
        let code = format!("Particles.SetCollisionSource({id}, '{name}')");
        crate::lua::attempt(|| {
            rusty::script::api::particle::register(&lua, bind(&lua, &scene)).unwrap();
            lua.load(&code).exec()
        })
    };
    let held = || {
        let scene = scene.borrow();
        let e = scene.world.particles(id).unwrap();
        e.collision_source
    };
    assert_eq!(held(), CollisionSource::Depth, "the default");
    set("static").unwrap();
    assert_eq!(held(), CollisionSource::Static);
    let err = set("Physics").unwrap_err().to_string();
    assert!(err.contains("unknown collision source"), "{err}");
    assert_eq!(held(), CollisionSource::Static, "unchanged");
}
