//! How many cubes are resident at once: up to the cap, the GPU's array layers and the budget.

use glam::Vec3;

use super::super::MAX_REFLECTION_PROBES;
use crate::fixture::{cube_file, Stage};
use rusty_scene::Scene;

const FACE: u32 = 4;

/// `n` probes 4 m apart along +X from the origin, each its own cube.
fn row(n: usize, name: &str) -> Scene {
    let mut scene = Scene::new();
    for k in 0..n {
        add(&mut scene, k, name);
    }
    scene
}

fn add(scene: &mut Scene, k: usize, name: &str) {
    let set = &mut scene.reflection_probes;
    let i = set.add(at(k), Vec3::ONE);
    set.set_cubemap(i, cube_file(&format!("{name}_{k}.ktx2"), FACE, k as u8));
}

fn at(k: usize) -> Vec3 {
    Vec3::new(4.0 * k as f32, 0.0, 0.0)
}

fn shown(r: &Stage, n: usize) -> Vec<usize> {
    (0..n)
        .filter(|&k| r.reflection_probes.probe_for(at(k)) != 0)
        .collect()
}

#[test]
fn gpu_every_probe_in_range_is_resident_up_to_the_cap() {
    let Some(mut r) = Stage::compressed() else {
        return;
    };
    let n = MAX_REFLECTION_PROBES + 4;
    let mut scene = row(100, "cap");
    r.update_reflection_probes(&scene, Vec3::ZERO);
    assert_eq!(shown(&r, n), Vec::from_iter(0..100), "all of a hundred");
    assert_eq!(r.reflection_probes.cubes, 102, "no more than they take");
    for k in 100..n {
        add(&mut scene, k, "cap");
    }
    r.update_reflection_probes(&scene, Vec3::ZERO);
    assert_eq!(shown(&r, n), Vec::from_iter(0..256), "not the 257th");
    let layers = Vec::from_iter(r.reflection_probes.uniforms().iter().map(|u| u.layer));
    let mut distinct = layers.clone();
    distinct.sort_unstable();
    distinct.dedup();
    assert_eq!(distinct.len(), 256, "each its own cube: {layers:?}");
    // As a scene loaded beside this one: what was resident is copied over on the GPU.
    assert_eq!(r.reflection_probes.loads, 256, "each file read once");
}

#[test]
fn gpu_a_small_budget_wins_over_the_cap() {
    let Some(mut r) = Stage::compressed() else {
        return;
    };
    let mut scene = Scene::new();
    for k in 0..60 {
        let set = &mut scene.reflection_probes;
        let i = set.add(at(k), Vec3::ONE);
        set.set_cubemap(i, cube_file(&format!("small_{k}.ktx2"), 128, k as u8));
    }
    // 128 KiB a cube: eight, two of them spares.
    scene.lighting_settings.reflections.budget_mb = 1;
    r.reflection_probes.force_bc6h(&r.on.gpu.device);
    if r.reflection_probes.format() != crate::cubemap::CUBE_FORMAT {
        return;
    }
    r.update_reflection_probes(&scene, Vec3::ZERO);
    assert_eq!(shown(&r, 60), Vec::from_iter(0..6));
}

#[test]
fn gpu_a_gpu_with_fewer_array_layers_holds_fewer_probes() {
    let Some(mut r) = Stage::within(256) else {
        return;
    };
    let scene = row(60, "layers");
    let scope =
        r.on.gpu
            .device
            .push_error_scope(wgpu::ErrorFilter::Validation);
    r.update_reflection_probes(&scene, Vec3::ZERO);
    let error = pollster::block_on(scope.pop());
    assert!(error.is_none(), "{error:?}");
    assert_eq!(shown(&r, 60), Vec::from_iter(0..40), "42 cubes, two spare");
}
