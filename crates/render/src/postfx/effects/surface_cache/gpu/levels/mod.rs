//! Each quality level: what it holds, and that it lights as the others do.

mod turn;

use super::rings::{down, on_wall, street, taken, wide, LONG};
use super::*;
use rusty_core::settings::quality::EffectQuality;

fn volume(scene: &mut Scene, set: impl Fn(&mut rusty_components::SurfaceCache)) {
    for id in scene.world.ids_with_post_processing() {
        set(&mut scene.world.post_processing_mut(id).unwrap().surface_cache);
    }
}

fn level(scene: &mut Scene, to: EffectQuality) {
    volume(scene, |s| s.quality = to);
}

const LEVELS: [EffectQuality; 3] = [
    EffectQuality::Low,
    EffectQuality::Medium,
    EffectQuality::High,
];

#[test]
fn gpu_a_street_is_lit_alike_at_every_level_and_the_memory_follows_it() {
    let Some(mut r) = renderer() else {
        return;
    };
    let mut scene = street();
    let points = [10.0f32, 14.0, 25.0, 50.0, 80.0];
    let mut seen = Vec::new();
    for to in LEVELS {
        level(&mut scene, to);
        let mut view = wide(&r);
        frames(&mut r, &mut view, &scene, &down(0.0), LONG);
        let light = points.map(|away| {
            let (light, share) = taken(&r, &view, &down(0.0), on_wall(-away));
            // Far off, a few pixels wide, `Low`'s texels take in the sky beside the wall.
            assert!(share > 0.85, "{to:?}, {away} m: {share}");
            light.x
        });
        let held = slots(&r, &view).len();
        let bytes = r.frame_counters.surface_cache_bytes;
        eprintln!("[surface cache] {to:?}: {light:?}, {held} patches in {bytes} bytes");
        seen.push((light, held, bytes));
    }
    let [low, medium, high] = &seen[..] else {
        unreachable!()
    };
    for other in [low, high] {
        for (own, theirs) in medium.0.iter().zip(other.0) {
            assert!((theirs / own - 1.0).abs() < 0.12, "{theirs} of {own}");
        }
    }
    assert_eq!([low.1, medium.1, high.1], [6_144, 16_384, 20_480]);
    assert!(4 * low.2 < 3 * medium.2 && medium.2 < high.2);
}

/// Down at a wide floor: one ring ends at 16 m and four at 128, six of the widest far past.
#[test]
fn gpu_the_rings_set_how_far_it_reaches() {
    let Some(mut r) = renderer() else {
        return;
    };
    let mut scene = floor();
    let ground = scene.find_entity_by_name("floor").unwrap();
    scene.world.transform_mut(ground).unwrap().scale = Vec3::new(2000.0, 0.1, 2000.0);
    let mut share = |size, rings, height| {
        volume(&mut scene, |s| {
            (s.quality, s.patch_size, s.rings) = (EffectQuality::Custom, size, rings);
        });
        let mut view = wide(&r);
        let cam = Camera::new(Vec3::new(0.0, height, 0.0), -90.0, -89.0);
        frames(&mut r, &mut view, &scene, &cam, SETTLED);
        taken(&r, &view, &cam, Vec3::ZERO).1
    };
    let one = [10.0, 20.0].map(|height| share(0.5, 1, height));
    let from_150 = [(0.5, 4), (2.0, 6)].map(|(size, rings)| share(size, rings, 150.0));
    eprintln!("[surface cache] one ring {one:?}, four and six from 150 m {from_150:?}");
    assert!(one[0] > 0.95 && one[1] == 0.0, "{one:?}");
    assert!(from_150[0] == 0.0 && from_150[1] > 0.95, "{from_150:?}");
}

/// A patch of the first ring in view traces them all, any other half.
#[test]
fn gpu_the_rays_of_a_patch_are_the_level_s() {
    let Some(mut r) = renderer() else {
        return;
    };
    let mut scene = floor();
    let mut counted = |rays, down: f32| {
        volume(&mut scene, |s| {
            (s.quality, s.rays) = (EffectQuality::Custom, rays);
        });
        let mut view = wide(&r);
        let cam = Camera::new(Vec3::new(0.0, down, -10.0), -90.0, -89.0);
        frames(&mut r, &mut view, &scene, &cam, 80);
        r.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        frames(&mut r, &mut view, &scene, &cam, 1);
        let c = &r.frame_counters;
        c.surface_cache_rays as f32 / c.surface_cache_patches as f32
    };
    // One traced again, and two that look for a wall every other frame.
    for (rays, height, each) in [(1, 4.0, 1.0), (8, 4.0, 8.0), (1, 20.0, 1.0), (8, 20.0, 4.0)] {
        let found = counted(rays, height) - 2.0;
        eprintln!("[surface cache] {rays} rays from {height} m: {found}");
        assert!((found - each).abs() < 0.35, "{rays}, {height} m: {found}");
    }
}
