use std::cell::RefCell;
use std::rc::Rc;

use mlua::Lua;
use rusty::components::particle::{EmitShape, ParticleEmitterComponent, TrailRef};
use rusty::core::curve::Range;
use rusty::scene::Scene;
use rusty::script::api::bind;

use super::{play, state, thrown};

#[test]
fn scripted_writes_keep_each_trail_with_its_particle() {
    let mut e = thrown(1.0);
    e.shape = EmitShape::Sphere { radius: 0.3 };
    e.lifetime = Range::constant(10.0);
    let (mut game, scene, id) = play(e, 3);
    crate::play::run(&mut game, 3);
    let trails = || -> Vec<TrailRef> {
        let scene = scene.borrow();
        let e = scene.world.particles(id).unwrap();
        e.runtime.particles.iter().map(|p| p.trail).collect()
    };
    let lua = Lua::new();
    rusty::script::api::particle::register(&lua, bind(&lua, &scene)).unwrap();
    let run = |code: String| lua.load(code).exec().unwrap();
    let was = trails();
    run(format!(
        "local l = Particles.GetParticles({id}); table.remove(l, 1); l[1], l[2] = l[2], l[1]
         Particles.SetParticles({id}, l)"
    ));
    assert_eq!(trails(), [was[2], was[1]]);
    run(format!(
        "Particles.ForEach({id}, function(p) p.vx = p.vx + 1 end)
         local a = Particles.GetArrays({id}, {{ 'x' }}); Particles.SetArrays({id}, a)"
    ));
    assert_eq!(trails(), [was[2], was[1]]);
    crate::play::run(&mut game, 1);
    assert_eq!(
        state(&scene, id).1.len(),
        3,
        "the removed one's still fades"
    );
    run(format!("Particles.Clear({id})"));
    assert!(state(&scene, id).1.is_empty());
}

#[test]
fn the_api_and_component_set_write_the_settings_and_keep_the_rest() {
    let mut scene = Scene::new();
    let id = scene.add_entity("Sparks".to_string());
    let e = ParticleEmitterComponent::default();
    scene.world.set_particles(id, Some(e));
    let scene = Rc::new(RefCell::new(scene));
    let lua = Lua::new();
    rusty::script::api::particle::register(&lua, bind(&lua, &scene)).unwrap();
    rusty::script::api::component::register(&lua, bind(&lua, &scene)).unwrap();
    let run = |code: String| lua.load(code).exec();
    run(format!(
        "Particles.SetTrails({id}, 1, {{ time = 2 }})
         Component.Set({id}, 'Particles', {{ trails = {{ min_vertex_distance = 0.5 }} }})
         Particles.SetTrails({id}, 0.5)"
    ))
    .unwrap();
    let typo = run(format!(
        "Component.Set({id}, 'Particles', {{ trails = {{ tmie = 1 }} }})"
    ));
    assert!(
        typo.as_ref().is_err_and(|e| e.to_string().contains("tmie")),
        "{typo:?}"
    );
    let trails = scene.borrow().world.particles(id).unwrap().trails.clone();
    let got = (trails.ratio, trails.time, trails.min_vertex_distance);
    assert_eq!(got, (0.5, 2.0, 0.5));
}
