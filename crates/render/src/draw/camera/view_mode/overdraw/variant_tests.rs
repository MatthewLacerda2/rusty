//! `"Overdraw"` through a surface variant's own module, and the ribbon and GPU particle twins.

use super::super::gpu_fixture::{near, RES};
use super::fixture::{empty, layers, read, slab, with_prepass};
use crate::{readback, RenderView, OFFSCREEN_FORMAT};
use glam::{Quat, Vec3};
use rusty_components::particle::{Particle, ParticleEmitterComponent, ParticleSimulation};
use rusty_components::ribbon::LineComponent;
use rusty_scene::create::{create_entity, Primitive};
use rusty_scene::rules::mesh::set_subdivisions;
use rusty_scene::view_mode::ViewMode;
use rusty_scene::Camera;
use rusty_shadergen::recipe::{BlockSel, ParamValue, PassKind, ShaderRecipe};
use rusty_shadergen::{bake_recipe, engine_shader_dir, DEFAULT_OUT_DIR};

struct Baked(String);

impl Drop for Baked {
    fn drop(&mut self) {
        for ext in ["wgsl", "params.json", "recipe.json"] {
            let _ = std::fs::remove_file(format!("{DEFAULT_OUT_DIR}/{}.{ext}", self.0));
        }
    }
}

/// A surface shader whose vertices swing 0.6 m along the normal: half the quad toward the camera.
fn waves() -> Baked {
    let name = format!("test_overdraw_waves_{}", std::process::id());
    let amplitude = [("amplitude".to_string(), ParamValue::Scalar(0.6))];
    let recipe = ShaderRecipe {
        pass: PassKind::Surface,
        name: name.clone(),
        blocks: vec![BlockSel {
            id: "vertex_waves".into(),
            params: amplitude.into_iter().collect(),
        }],
    };
    bake_recipe(&recipe, engine_shader_dir(), DEFAULT_OUT_DIR).expect("bakes");
    Baked(name)
}

/// Every pixel of the middle half of the frame.
fn middle(r: &mut crate::Renderer, scene: &mut rusty_scene::Scene) -> Vec<[u8; 3]> {
    let mut view = RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, RES, RES);
    let out = view.color_target_view().unwrap();
    let eye = Camera::new(Vec3::ZERO, -90.0, 0.0);
    r.render(&mut view, scene, &eye, &out, false);
    let target = view.color_target().unwrap();
    let px = readback::read_texture_rgba8(&r.device, &r.queue, target, RES, RES);
    let range = RES / 4..RES * 3 / 4;
    range
        .clone()
        .flat_map(|y| range.clone().map(move |x| (x, y)))
        .map(|(x, y)| {
            let i = ((y * RES + x) * 4) as usize;
            [px[i], px[i + 1], px[i + 2]]
        })
        .collect()
}

#[test]
fn gpu_a_vertex_block_surface_moving_toward_the_camera_reads_one_on_a_primed_camera() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let baked = waves();
    let (mut scene, cam) = empty();
    slab(&mut scene, "Wall", -4.0, None);
    let id = create_entity(&mut scene, "Water", Some(Primitive::Plane));
    set_subdivisions(&mut scene.world.mesh_mut(id).unwrap(), 32).unwrap();
    {
        let mut t = scene.world.transform_mut(id).unwrap();
        t.position = Vec3::new(0.0, 0.0, -2.0);
        t.rotation = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
        t.scale = Vec3::new(0.1, 1.0, 0.1);
    }
    let key = scene.ensure_material_key(id).unwrap();
    scene.materials.get_mut(&key).unwrap().shader = Some(baked.0.clone());
    with_prepass(&mut scene, cam);
    r.depth_priming = true;
    scene
        .cameras
        .view_modes
        .set(Some(cam), ViewMode::parse("Overdraw").unwrap());
    let pixels = middle(&mut r, &mut scene);
    assert_eq!(r.frame_counters.primed_passes, 1, "the forward pass primed");
    for (i, px) in pixels.iter().enumerate() {
        near(*px, layers(1), &format!("pixel {i} of the middle"));
    }
}

#[test]
fn gpu_a_ribbon_adds_a_layer_over_the_wall() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let (mut scene, cam) = empty();
    slab(&mut scene, "Wall", -3.0, None);
    let id = scene.add_entity("Beam".into());
    let mut line = LineComponent {
        positions: vec![Vec3::new(-2.0, 0.0, -2.0), Vec3::new(2.0, 0.0, -2.0)],
        ..LineComponent::default()
    };
    line.style.width = rusty_core::curve::Curve::constant(1.0);
    scene.world.set_line(id, Some(line));
    near(read(&mut r, &mut scene, cam), layers(2), "wall and ribbon");
}

#[test]
fn gpu_a_gpu_simulated_particle_adds_a_layer_over_the_wall() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let (mut scene, cam) = empty();
    slab(&mut scene, "Wall", -3.0, None);
    let id = scene.add_entity("Sparks".into());
    let mut emitter = ParticleEmitterComponent {
        simulation: ParticleSimulation::Gpu,
        ..ParticleEmitterComponent::default()
    };
    let at = Vec3::new(0.0, 0.0, -2.0);
    emitter.runtime.initialized = true;
    emitter
        .runtime
        .gpu
        .add(Particle::at(at, 2.0, [1.0; 4], 99.0));
    emitter.runtime.gpu.step(1.0 / 60.0);
    scene.world.set_particles(id, Some(emitter));
    near(
        read(&mut r, &mut scene, cam),
        layers(2),
        "wall and GPU sprite",
    );
}
