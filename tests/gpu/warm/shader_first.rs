//! A level whose first thing to make is a custom shader, compiled over many frames.

use std::time::Duration;

use rusty::components::particle::ParticleEmitterComponent;
use rusty::render::warm::Warming;
use rusty::scene::{MaterialAsset, Scene};

use crate::gpu::height_map::Boost;

use super::first_frame::prepare;

/// An emitter alone: no mesh, texture, sky or lightmap is listed before its shader.
fn sparks(shader: &str) -> String {
    let dir = crate::temp::dir().join("rusty_warm_shader_first");
    std::fs::create_dir_all(&dir).unwrap();
    let mut scene = Scene::new();
    scene.skybox_path = String::new();
    let glow = MaterialAsset {
        shader: Some(shader.to_string()),
        ..MaterialAsset::default()
    };
    scene.materials.insert("glow".into(), glow);
    let mut emitter = ParticleEmitterComponent::default();
    emitter.render.material = Some("glow".into());
    let id = scene.add_entity("Sparks".into());
    scene.world.set_particles(id, Some(emitter));
    let path = rusty::core::paths::to_slash(&dir.join("sparks.scene"));
    rusty::edit::save_to_file(&scene, &path).unwrap();
    path
}

/// Each frame that waits must leave the compile running: one started over never ends.
#[test]
fn gpu_a_level_whose_first_item_is_a_shader_finishes_warming() {
    let Some(mut renderer) = rusty::render::test_gpu::headless_or_skip(32, 32) else {
        return;
    };
    let boost = Boost::bake("test_warm_shader_first");
    let prepared = prepare(&sparks(&boost.0));
    let mut warming = Warming::plan(prepared.data());
    // Up to 20 s in few frames, so a compile started a frame cannot fill the machine.
    let done = (0..11).any(|n| {
        while renderer.warm_step(prepared.data(), &mut warming) {}
        if !warming.is_done() {
            std::thread::sleep(Duration::from_millis(10 << n));
        }
        warming.is_done()
    });
    assert!(done, "{warming:?}");
}
