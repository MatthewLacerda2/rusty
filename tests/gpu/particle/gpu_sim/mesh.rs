//! A `Gpu` mesh emitter draws the picture its `Cpu` twin does, through the real play loop.

use glam::{Quat, Vec3};
use rusty::components::particle::{EmitShape, ParticleSimulation, SimulationSpace};
use rusty::components::{LightComponent, MaterialAsset, ParticleRenderMode, RenderMode};
use rusty::core::curve::{Curve, Range};
use rusty::dev::capture::CaptureHost;
use rusty::scene::LightType;

use super::{emit, emitter, world};
use crate::gpu::fog::scene::shot;

/// 64 x 64 pixels of 25 tumbling boxes, half a second in.
fn picture(
    host: &mut CaptureHost,
    simulation: ParticleSimulation,
    (space, material): (SimulationSpace, &MaterialAsset),
) -> Option<Vec<[u8; 3]>> {
    let mut e = emitter(simulation);
    e.simulation_space = space;
    e.shape = EmitShape::Sphere { radius: 1.0 };
    e.speed = Range::new(0.2, 1.0);
    e.size = Range::new(0.3, 0.7);
    e.rotation = Range::new(0.0, 360.0);
    e.rotation_speed = Curve::constant(180.0);
    // The ticks a frame replays all fall as the emitter stands then: a turned `Local` one's differ.
    e.gravity = match space {
        SimulationSpace::World => Vec3::new(0.0, -0.5, 0.0),
        SimulationSpace::Local => Vec3::ZERO,
    };
    e.seed = 3148;
    e.render.mode = ParticleRenderMode::Mesh;
    e.render.mesh = Some("Box".into());
    e.render.material = Some("chip".into());
    let (mut game, id) = world(e);
    {
        let mut scene = game.scene().borrow_mut();
        scene.materials.insert("chip".into(), material.clone());
        let sun = scene.add_entity("Sun".into());
        let light = LightComponent {
            light_type: LightType::Directional,
            intensity: 3.0,
            ..rusty::edit::authoring::default_light()
        };
        scene.world.set_light(sun, Some(light));
        let mut at = scene.world.transform_mut(sun).expect("placed");
        at.rotation = Quat::from_euler(glam::EulerRot::YXZ, 0.6, -0.7, 0.0);
    }
    assert_eq!(emit(&game, id, 25), 25);
    crate::play::run(&mut game, 15);
    {
        let mut scene = game.scene().borrow_mut();
        let mut at = scene.world.transform_mut(id).expect("placed");
        (at.position, at.rotation) = (Vec3::X * 0.3, Quat::from_rotation_z(0.5));
    }
    crate::play::run(&mut game, 15);
    let name = format!("mesh_{}_{}", simulation.name(), space.name());
    let img = shot(host, &game.scene().borrow(), &name)?;
    Some(img.pixels().map(|p| p.0).collect())
}

#[test]
fn a_gpu_and_a_cpu_mesh_emitter_of_one_seed_draw_one_picture() {
    let mut host = CaptureHost::new();
    let solid = MaterialAsset {
        base_color: [0.8, 0.3, 0.1],
        ..Default::default()
    };
    let glass = MaterialAsset {
        render_mode: RenderMode::Transparent,
        alpha: 0.5,
        ..solid.clone()
    };
    for (space, material) in [
        (SimulationSpace::World, &solid),
        (SimulationSpace::Local, &solid),
        (SimulationSpace::World, &glass),
    ] {
        let mut of = |simulation| picture(&mut host, simulation, (space, material));
        let (Some(gpu), Some(cpu)) = (of(ParticleSimulation::Gpu), of(ParticleSimulation::Cpu))
        else {
            return;
        };
        let lit = cpu.iter().filter(|p| p[0] > 40).count();
        assert!(lit > 400, "{space:?}: the boxes show: {lit}");
        let far = |(a, b): &(&[u8; 3], &[u8; 3])| (0..3).any(|i| a[i].abs_diff(b[i]) > 8);
        let off = gpu.iter().zip(&cpu).filter(far).count();
        println!("{space:?}: {off} of 4096 pixels apart");
        // Lavapipe: an edge pixel or two.
        assert!(off < 41, "{space:?}: {off} of 4096 pixels are apart");
    }
}
