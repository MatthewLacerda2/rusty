use std::time::{Duration, Instant};

use glam::Vec3;

use crate::gpu::memory::Reader;
use crate::passes::shadows::maps::gpu_tests::{draw, view, RES};
use crate::{RenderView, Renderer};
use rusty_core::frame_stats::CardMemory;
use rusty_core::settings::quality::LampAtlas;
use rusty_scene::create::{create_entity, Primitive};
use rusty_scene::Scene;

pub(super) const ROOMY: Reader = |_| card(4000);

pub(super) fn card(free_mb: u64) -> Option<CardMemory> {
    Some(CardMemory {
        total: 6000 << 20,
        free: Some(free_mb << 20),
        used: Some(0),
    })
}

/// A floor and boxes that stand still under `lamps` lamps over the camera's view.
pub(super) fn room(lamps: usize) -> Scene {
    let mut scene = Scene::new();
    scene.skybox_path = String::new();
    let mut block = |at: Vec3, scale: Vec3| {
        let id = create_entity(&mut scene, "Block", Some(Primitive::Box));
        let mut t = scene.world.transform_mut(id).unwrap();
        (t.position, t.scale) = (at, scale);
        drop(t);
        scene.world.set_static(id, true);
    };
    block(Vec3::new(0.0, -0.5, 0.0), Vec3::new(20.0, 1.0, 20.0));
    block(Vec3::new(0.0, 0.6, 0.0), Vec3::new(1.0, 0.2, 1.0));
    (0..lamps).for_each(|i| lamp(&mut scene, i as f32 * 0.4 - 0.6));
    scene
}

fn lamp(scene: &mut Scene, x: f32) {
    let id = rusty_scene::create::create_live_light(scene, "Lamp", Primitive::PointLight);
    scene.world.transform_mut(id).unwrap().position = Vec3::new(x, 2.5, 0.5);
    let mut light = scene.world.light_mut(id).unwrap();
    (light.range, light.intensity, light.cast_shadows) = (12.0, 8.0, true);
}

/// A renderer whose atlas follows `card`.
pub(super) fn on_card(card: Reader) -> Option<(Renderer, RenderView)> {
    let mut r = crate::test_gpu::headless_or_skip(RES, RES)?;
    r.fit_memory(true);
    r.pretend_card(card);
    let view = view(&r);
    Some((r, view))
}

pub(super) fn side_by_side(r: &Renderer) -> [u32; 2] {
    let atlas = &r.shadow_renderer.atlas.texture;
    [atlas.width(), atlas.height()]
}

/// The texels of every tile the last frame drew, with where it lies.
fn tiles(r: &Renderer) -> Vec<([u32; 2], Vec<u8>)> {
    let atlas = &r.shadow_renderer.atlas;
    let size = (atlas.texture.width(), atlas.texture.height());
    let texels = crate::readback::read_texture_bytes(&r.device, &r.queue, &atlas.texture, size, 4);
    let tile = |[x, y]: [u32; 2], side: u32| {
        let row = |y: u32| ((y * size.0 + x) as usize * 4)..((y * size.0 + x + side) as usize * 4);
        (y..y + side)
            .flat_map(|y| texels[row(y)].to_vec())
            .collect()
    };
    (atlas.drawn().iter())
        .map(|t| (t.origin, tile(t.origin, t.size)))
        .collect()
}

/// Frames until the atlas takes another size, and what they baked.
fn until_resized(r: &mut Renderer, view: &mut RenderView, scene: &Scene) -> u32 {
    let was = side_by_side(r);
    let (start, mut baked) = (Instant::now(), 0);
    while side_by_side(r) == was {
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "stuck at {was:?}"
        );
        draw(r, view, scene);
        baked += r.frame_counters.shadow_atlas_rebaked;
    }
    baked
}

#[test]
fn gpu_a_tile_keeps_its_place_and_its_texels_when_the_atlas_grows() {
    let Some((mut r, mut view)) = on_card(ROOMY) else {
        return;
    };
    let mut scene = room(1);
    draw(&mut r, &mut view, &scene);
    // 6 of 512²: 12 MB.
    assert_eq!(side_by_side(&r), [2048, 1024]);
    let before = tiles(&r);
    assert_eq!(before.len(), 6);
    assert!(
        before.iter().any(|(_, t)| t.iter().any(|&b| b != t[0])),
        "control: drawn"
    );
    lamp(&mut scene, 0.6);
    draw(&mut r, &mut view, &scene);
    let crowded = r.frame_counters.shadow_atlas_rebaked;
    assert_eq!(side_by_side(&r), [2048, 1024], "not for a flash");
    let held = tiles(&r);
    let baked = until_resized(&mut r, &mut view, &scene);
    assert_eq!(side_by_side(&r), [2048, 2048]);
    // The second lamp's alone, now at their whole size.
    assert!(crowded >= 6 && baked == 6, "{crowded}, then {baked}");
    let after = tiles(&r);
    let kept = held.iter().filter(|tile| after.contains(tile)).count();
    assert_eq!((kept, after.len()), (6, 12));
    let still = draw(&mut r, &mut view, &scene);
    assert_eq!(r.frame_counters.shadow_atlas_rebaked, 0);

    // As if it had been that size all along.
    let texels = r.quality.shadows;
    r.quality.shadows.lamp_atlas_resolution = LampAtlas::Side(2048);
    assert!(draw(&mut r, &mut view, &scene) == still);
    r.quality.shadows = texels;
}

#[test]
fn gpu_a_card_that_runs_short_gets_most_of_the_atlas_back_and_lamps_stay_shadowed() {
    let Some((mut r, mut view)) = on_card(ROOMY) else {
        return;
    };
    // With room for the new one beside the old, and with none, when the old one goes first.
    for (short, frames) in [((|_| card(24)) as Reader, 3), (|_| card(0), 1)] {
        let scene = room(2);
        r.pretend_card(ROOMY);
        draw(&mut r, &mut view, &scene);
        assert_eq!(side_by_side(&r), [2048, 2048]);
        r.pretend_card(short);
        for frame in 0..frames {
            draw(&mut r, &mut view, &scene);
            assert_eq!(side_by_side(&r), [1024, 1024]);
            let c = r.frame_counters;
            assert_eq!((c.shadowed_lights, c.shadow_lights_dropped), (2, 0));
            assert_eq!(c.shadow_atlas_rebaked > 0, frame == 0, "it settles");
        }
    }
}
