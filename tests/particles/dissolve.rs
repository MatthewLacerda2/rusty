//! The `Dissolve` shape as the sim sees it: authored and saved like any, and never born here.

use std::cell::RefCell;
use std::rc::Rc;

use mlua::Lua;
use rusty::components::particle::{EmitShape, ParticleEmitterComponent, ParticleSimulation};
use rusty::scene::Scene;
use rusty::script::api::bind;

fn scene(simulation: ParticleSimulation) -> (Rc<RefCell<Scene>>, Lua, u32) {
    let mut scene = Scene::new();
    let id = scene.add_entity("Body".to_string());
    let emitter = ParticleEmitterComponent {
        simulation,
        rate: 600.0,
        ..Default::default()
    };
    scene.world.set_particles(id, Some(emitter));
    let scene = Rc::new(RefCell::new(scene));
    let lua = Lua::new();
    rusty::script::api::particle::register(&lua, bind(&lua, &scene)).unwrap();
    rusty::script::api::component::register(&lua, bind(&lua, &scene)).unwrap();
    (scene, lua, id)
}

fn shape(scene: &Rc<RefCell<Scene>>, id: u32) -> EmitShape {
    scene.borrow().world.particles(id).unwrap().shape
}

#[test]
fn set_shape_component_set_and_a_save_hold_the_density() {
    let (scene, lua, id) = scene(ParticleSimulation::Gpu);
    let run = |line: String| lua.load(line).exec();
    run(format!("Particles.SetShape({id}, 'dissolve')")).unwrap();
    assert_eq!(shape(&scene, id), EmitShape::Dissolve { density: 1.0 });
    run(format!(
        "Particles.SetShape({id}, 'Dissolve', {{ density = 7 }})"
    ))
    .unwrap();
    assert_eq!(shape(&scene, id), EmitShape::Dissolve { density: 1.0 });
    let set = |shape: &str| {
        run(format!(
            "Component.Set({id}, 'Particles', {{ shape = {{ Dissolve = {shape} }} }})"
        ))
    };
    set("{ density = 0.25 }").unwrap();
    let error = set("{ densty = 1 }").expect_err("an unknown key");
    assert!(error.to_string().contains("densty"), "{error}");
    let want = EmitShape::Dissolve { density: 0.25 };
    assert_eq!(shape(&scene, id), want);
    let saved = serde_json::to_string(&*scene.borrow().world.particles(id).unwrap()).unwrap();
    let loaded: ParticleEmitterComponent = serde_json::from_str(&saved).unwrap();
    assert_eq!(loaded.shape, want);
}

#[test]
fn the_sim_makes_and_counts_none_and_a_cpu_emitter_says_so_once() {
    for simulation in [ParticleSimulation::Gpu, ParticleSimulation::Cpu] {
        let (scene, lua, id) = scene(simulation);
        let line = format!(
            "Particles.SetShape({id}, 'Dissolve')
             return Particles.Emit({id}, 5) + Particles.Burst({id})"
        );
        assert_eq!(lua.load(line).eval::<u32>().unwrap(), 0);
        let mut game = crate::play::playing(scene.clone(), 20.0);
        crate::play::run(&mut game, 5);
        let scene = scene.borrow();
        let e = scene.world.particles(id).unwrap();
        assert_eq!(e.live_count(), 0);
        let cpu = simulation == ParticleSimulation::Cpu;
        assert_eq!(e.runtime.surface_warned, cpu, "{simulation:?}");
    }
}

#[test]
fn a_change_to_or_from_the_shape_forgets_a_gpu_emitters_particles() {
    let (scene, lua, id) = scene(ParticleSimulation::Gpu);
    let count = |line: &str| -> u32 {
        let line = format!("{line} return Particles.GetCount({id})");
        lua.load(line).eval().unwrap()
    };
    assert_eq!(count(&format!("Particles.Emit({id}, 5)")), 5);
    let sphere = format!("Particles.SetShape({id}, 'Sphere')");
    assert_eq!(count(&sphere), 5, "another shape keeps them");
    let epoch = || {
        scene
            .borrow()
            .world
            .particles(id)
            .unwrap()
            .runtime
            .gpu
            .epoch()
    };
    let before = epoch();
    let set = format!("Component.Set({id}, 'Particles', {{ shape = {{ Dissolve = {{}} }} }})");
    assert_eq!(count(&set), 0);
    let dissolving = epoch();
    assert_ne!(before, dissolving);
    count(&sphere);
    assert_ne!(dissolving, epoch(), "the renderer's ring too");
}
