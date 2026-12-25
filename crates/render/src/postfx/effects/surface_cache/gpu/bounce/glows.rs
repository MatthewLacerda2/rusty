//! Objects that glow: small ones, found on purpose, and one too bright for the screen's targets.

use super::*;
use crate::postfx::effects::surface_cache::gpu::screen::crawl;
use crate::postfx::effects::surface_cache::lamps;
use rusty_components::{MaterialAsset, MaterialComponent, RenderMode};

fn eye() -> Camera {
    Camera::new(Vec3::new(2.5, 1.5, 2.5), -135.0, -10.0)
}

/// A cube of one power, whatever its side.
fn glowing(side: f32) -> Scene {
    let mut scene = closed(0.0, Vec3::new(6.0, 3.0, 6.0), [0.5; 3]);
    let cube = (Vec3::new(0.5, 1.2, 0.0), Vec3::splat(side));
    ssil::block(&mut scene, "cube", cube, BLACK);
    scene.materials.get_mut("cube").unwrap().emissive = [4.0 / (side * side); 3];
    scene
}

/// The large one is past what a ray is aimed at: chance finds it.
#[test]
fn gpu_a_small_glow_holds_still_and_gives_what_a_large_one_of_its_power_does() {
    let Some(mut r) = renderer() else {
        return;
    };
    let small = glowing(0.15);
    let most = crawl(&mut r, &small, &eye());
    assert!(most <= 6, "{most} levels");
    let [small, large] = [small, glowing(1.2)].map(|scene| {
        let mut view = ssil::view(&r);
        frames(&mut r, &mut view, &scene, &eye(), 2 * SETTLED);
        everywhere(&r, &view)
    });
    eprintln!("[surface cache] a glow 0.15 m wide gives {small}, 1.2 m {large}");
    assert!((small / large - 1.0).abs() < 0.12, "{small} and {large}");
}

/// A light far past what the screen's half floats hold.
#[test]
fn gpu_a_glow_of_300000_leaves_no_infinity_or_nan_on_screen() {
    let Some(mut r) = renderer() else {
        return;
    };
    let mut scene = closed(0.0, Vec3::new(4.0, 3.0, 4.0), [0.5; 3]);
    let panel = (Vec3::new(-0.5, 1.5, -1.8), Vec3::splat(1.0));
    ssil::block(&mut scene, "panel", panel, BLACK);
    scene.materials.get_mut("panel").unwrap().emissive = [300_000.0; 3];
    let cam = Camera::new(Vec3::new(1.5, 1.5, 1.5), -135.0, -10.0);
    let mut view = ssil::view(&r);
    let mut most = 0.0f32;
    for _ in 0..4 {
        frames(&mut r, &mut view, &scene, &cam, 24);
        let light = corner::read(&r, &view);
        assert!(light.iter().all(|l| l.is_finite()), "not finite");
        most = light.iter().map(|l| l.max_element()).fold(most, f32::max);
    }
    eprintln!("[surface cache] a glow of 300000: at most {most} on screen");
    // Past 65504 some adapters write an infinity, lavapipe that number.
    assert!(most > 60_000.0 && most < 65_504.0, "{most}");
}

/// Each beside a bulb of the same glow.
#[test]
fn gpu_only_a_glow_a_ray_can_meet_is_aimed_at() {
    let Some(mut r) = renderer() else {
        return;
    };
    let at = |i: usize| (Vec3::new(i as f32, 1.0, 0.0), Vec3::splat(0.2));
    let mut scene = dark();
    let mut ids = Vec::new();
    for (i, name) in [
        "bulb",
        "tube",
        "grate",
        "lamp",
        "bush",
        "mover",
        "off layer",
    ]
    .iter()
    .enumerate()
    {
        ids.push(ssil::block(&mut scene, name, at(i), BLACK));
        scene.materials.get_mut(*name).unwrap().emissive = [4.0; 3];
    }
    scene.materials.get_mut("tube").unwrap().render_mode = RenderMode::Transparent;
    scene.materials.get_mut("grate").unwrap().render_mode = RenderMode::Cutout;
    let light = ssil::point(1.0, rusty_components::LightMode::Realtime);
    scene.world.set_light(ids[3], Some(light));
    scene.world.mesh_mut(ids[4]).unwrap().ray_mesh = Some("Sphere".into());
    scene.world.set_static(ids[5], false);
    let cam = scene.find_entity_by_name("Camera").unwrap();
    scene.world.camera_mut(cam).unwrap().culling_mask = !(1 << 5);
    scene.world.set_layer(ids[6], 5);
    let listed = |r: &mut Renderer, scene: &Scene| -> Vec<u32> {
        r.extract_scene(scene);
        let drawn = r.retained.scene(scene.id()).unwrap();
        let slot = |s: u32| {
            ids.iter()
                .position(|&id| drawn.object(id).unwrap().slot == s)
        };
        let glows = lamps::glows(scene, drawn, &r.retained.records);
        glows.iter().map(|g| slot(g.id).unwrap() as u32).collect()
    };
    assert_eq!(listed(&mut r, &scene), [0], "the bulb alone");
    // A clear pane over it, of a brighter glow, leaves it its own.
    let glass = MaterialAsset {
        render_mode: RenderMode::Transparent,
        emissive: [40.0; 3],
        ..MaterialAsset::default()
    };
    scene.materials.insert("glass".into(), glass);
    let mut slots = MaterialComponent::new("bulb");
    slots.materials = ["bulb", "glass"].map(String::from).to_vec();
    scene.world.set_material(ids[0], Some(slots));
    let mut mesh = scene.world.mesh_mut(ids[0]).unwrap();
    let end = mesh.indices.len() as u32;
    mesh.ranges = vec![0..6, 6..end];
    mesh.vertices_mut();
    drop(mesh);
    r.extract_scene(&scene);
    let drawn = r.retained.scene(scene.id()).unwrap();
    let glows = lamps::glows(&scene, drawn, &r.retained.records);
    assert_eq!(glows.len(), 1);
    assert_eq!(glows[0].light.color, [4.0; 3]);
}

/// They take no ray from the bulb.
#[test]
fn gpu_a_bulb_among_clear_tubes_holds_still() {
    let Some(mut r) = renderer() else {
        return;
    };
    let mut scene = glowing(0.15);
    for i in 0..20 {
        let at = Vec3::new(0.3 * (i % 5) as f32 - 0.6, 1.8, 0.3 * (i / 5) as f32 - 0.5);
        let name = format!("tube {i}");
        ssil::block(&mut scene, &name, (at, Vec3::splat(0.15)), BLACK);
        let tube = scene.materials.get_mut(&name).unwrap();
        (tube.emissive, tube.render_mode) = ([4.0 / 0.0225; 3], RenderMode::Transparent);
    }
    let most = crawl(&mut r, &scene, &eye());
    assert!(most <= 6, "{most} levels");
}
