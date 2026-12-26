//! How far SSIL looks: a cell of the ring that lights the point.

use super::*;
use crate::test_gpu::run_probe;
use rusty_scene::lighting::lightmap_set::LightmapEntry;
use rusty_shadergen::compose;

const PROBE: &str = "
#import surface_cache::band::cell_over
@group(0) @binding(0) var<storage, read_write> out: array<vec4<f32>>;
@compute @workgroup_size(1)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let off = vec3<f32>(1.0, f32(id.x), -2.0);
    let four = cell_over(off, 0.5, 4, 64);
    out[id.y * 64u + id.x] = vec4<f32>(four, cell_over(off, 2.0, 1, 64), 0.0, 0.0);
}
";

/// The rings of 0.5 m cells end at 15, 30 and 60 m, each giving way over its last fifth.
#[test]
fn gpu_a_cell_doubles_with_each_ring_and_jumps_nowhere() {
    let Some(r) = renderer() else {
        return;
    };
    let base = rusty_shadergen::engine_shader_dir();
    let mut composer = compose::composer_with_common(base).unwrap();
    let module = compose::compose(&mut composer, PROBE, "cell_probe").unwrap();
    let source = wgpu::ShaderSource::Naga(std::borrow::Cow::Owned(module));
    let out = run_probe(&r.device, &r.queue, source);
    let by_metre: Vec<f32> = out[..64].iter().map(|o| o[0]).collect();
    eprintln!("[surface cache] cells by metre: {by_metre:?}");
    let want = [
        (3, 0.5),
        (12, 0.5),
        (15, 1.0),
        (24, 1.0),
        (30, 2.0),
        (48, 2.0),
        (60, 4.0),
    ];
    for (metres, cell) in want {
        assert_eq!(by_metre[metres], cell, "{metres} m off");
    }
    assert!(by_metre[13] > 0.5 && by_metre[13] < by_metre[14] && by_metre[14] < 1.0);
    assert!(out[..64].iter().all(|o| o[1] == 2.0), "one ring");
}

/// The wall's face is at -5.9.
const BY_WALL: Vec3 = Vec3::new(0.0, 0.0, -4.7);

fn eye() -> Camera {
    Camera::new(Vec3::new(0.0, 1.5, -2.0), -90.0, -30.0)
}

/// SSIL's light on the floor 1.2 m from the wall.
fn by_wall(r: &mut Renderer, scene: &Scene) -> f32 {
    let mut view = ssil::view(r);
    frames(r, &mut view, scene, &eye(), 40);
    at(&near(r, &view), &eye(), BY_WALL).x
}

#[test]
fn gpu_ssil_looks_no_farther_than_a_patch_nor_than_its_radius() {
    let Some(mut r) = renderer() else {
        return;
    };
    let mut scene = walled().0;
    ssil_on(&mut scene, true);
    switch(&mut scene, false);
    let alone = by_wall(&mut r, &scene);
    let [small, large] = [0.25, 2.0].map(|size| {
        patches_of(&mut scene, size);
        by_wall(&mut r, &scene)
    });
    volume(&mut scene, |v| v.ssil.radius = 0.3);
    let held = by_wall(&mut r, &scene);
    eprintln!("[surface cache] alone {alone}, by 0.25 m patches {small}, by 2 m {large}, at a radius of 0.3 m {held}");
    assert!(alone > 0.01, "{alone}");
    assert!(small.abs() < 0.001 * alone, "{small} of {alone}");
    assert!(large.abs() > 0.05 * alone, "{large} of {alone}");
    assert!(held.abs() < 0.5 * large.abs(), "{held} of {large}");
}

/// The cache leaves it alone, so SSIL goes on there, but for later bounces off what the cache
/// lights.
#[test]
fn gpu_a_lightmapped_floor_keeps_ssil_whole() {
    let Some(mut r) = renderer() else {
        return;
    };
    let mut scene = walled().0;
    ssil_on(&mut scene, true);
    let name = format!("pairing_page_{}.png", std::process::id());
    let page = rusty_test_support::temp::dir().join(name);
    let grey = image::RgbaImage::from_pixel(8, 8, image::Rgba([40, 40, 40, 255]));
    grey.save(&page).unwrap();
    scene.lightmaps.pages = vec![page.to_string_lossy().into_owned()];
    let entity = scene.find_entity_by_name("floor").unwrap();
    scene.lightmaps.insert(LightmapEntry {
        entity,
        page: 0,
        scale_offset: [1.0, 1.0, 0.0, 0.0],
    });
    for (bounces, least) in [(1, 0.98), (3, 0.8)] {
        ssil::set_bounces(&mut scene, bounces);
        let [alone, beside] = [false, true].map(|on| {
            switch(&mut scene, on);
            by_wall(&mut r, &scene)
        });
        eprintln!("[surface cache] on a page, {bounces} bounces: {alone} alone, {beside} beside");
        assert!(beside > least * alone && beside < 1.02 * alone, "{beside}");
    }
    let _ = std::fs::remove_file(&page);
}
