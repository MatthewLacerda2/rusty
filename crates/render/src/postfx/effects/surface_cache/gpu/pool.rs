//! Which patches the pool holds, and which go.

use super::*;
use crate::postfx::effects::surface_cache::targets::POOL;
use std::collections::BTreeSet;

/// Down at the floor at `x`: about 5 m of it across.
fn over(x: f32) -> Camera {
    Camera::new(Vec3::new(x, 4.0, -10.0), -90.0, -89.0)
}

fn near(patches: &[Patch], x: f32) -> usize {
    let near = |p: &&Patch| (p.position[0] - x).abs() < 3.5;
    patches.iter().filter(near).count()
}

fn pooled(size: u32, test: impl FnOnce()) {
    let was = POOL.replace(size);
    test();
    POOL.set(was);
}

/// Each cell and side once: no two askers were given one slot, and no slot past the end.
fn assert_whole(patches: &[Patch]) {
    let keys: BTreeSet<_> = patches.iter().map(|p| (p.cell, p.side)).collect();
    assert_eq!(keys.len(), patches.len(), "a patch held twice");
}

#[test]
fn gpu_a_full_pool_gives_up_the_patches_longest_unseen() {
    let Some(mut r) = renderer() else {
        return;
    };
    let scene = floor();
    let mut view = ssil::view(&r);
    frames(&mut r, &mut view, &scene, &over(-7.0), 64);
    let one = patches(&r, &view).len() as u32;
    assert!(one > 60, "{one} patches a view");
    // Room for two views and a half.
    let size = one * 5 / 2;
    pooled(size, || {
        let mut view = ssil::view(&r);
        for x in [-7.0, 0.0] {
            frames(&mut r, &mut view, &scene, &over(x), 64);
        }
        let held = patches(&r, &view);
        let [first, second] = [-7.0, 0.0].map(|x| near(&held, x));
        assert!(held.len() < size as usize, "not full yet: {}", held.len());
        frames(&mut r, &mut view, &scene, &over(7.0), 64);
        let held = patches(&r, &view);
        assert_eq!(held.len(), size as usize, "full");
        assert_whole(&held);
        let now = [-7.0, 0.0, 7.0].map(|x| near(&held, x));
        eprintln!("[surface cache] pool {size}: {first} {second}, then {now:?}");
        assert_eq!(now[1], second, "the newer are all kept");
        assert!(now[0] < first, "the oldest went");
        assert!(now[2] >= one as usize * 9 / 10, "the new view is held");
    });
}

#[test]
fn gpu_a_pool_smaller_than_the_view_fills_and_keeps_what_it_saw_this_frame() {
    let Some(mut r) = renderer() else {
        return;
    };
    let scene = walled().0;
    for size in [1, 7, 300] {
        pooled(size, || {
            let mut view = ssil::view(&r);
            frames(&mut r, &mut view, &scene, &above(), 20);
            let held = patches(&r, &view);
            assert_eq!(held.len(), size as usize, "full");
            assert_whole(&held);
        });
    }
}

#[test]
fn gpu_a_patch_unseen_past_its_keep_is_counted_out_and_its_slot_reused() {
    let Some(mut r) = renderer() else {
        return;
    };
    let scene = floor();
    let mut view = ssil::view(&r);
    let settle = |r: &mut Renderer| r.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    frames(&mut r, &mut view, &scene, &over(-7.0), 64);
    settle(&mut r);
    frames(&mut r, &mut view, &scene, &over(-7.0), 1);
    let one = patches(&r, &view).len();
    let c = &r.frame_counters;
    assert_eq!(c.surface_cache_patches as usize, one);
    assert_eq!(c.surface_cache_rays, 4 * one as u64);
    assert!(
        c.surface_cache_bytes > 14_000_000,
        "{}",
        c.surface_cache_bytes
    );
    // Up at the sky.
    let sky = Camera::new(Vec3::new(-7.0, 4.0, -10.0), -90.0, 89.0);
    for (n, held) in [(100, one), (super::super::KEEP, 0)] {
        frames(&mut r, &mut view, &scene, &sky, n);
        settle(&mut r);
        frames(&mut r, &mut view, &scene, &sky, 1);
        assert_eq!(r.frame_counters.surface_cache_patches as usize, held);
    }
    frames(&mut r, &mut view, &scene, &over(7.0), 64);
    let slots = slots(&r, &view);
    let used = slots.iter().rposition(|p| p.seen > 0).unwrap();
    assert!(used < 2 * one, "slot {used} used: the free ones came first");
}

#[test]
fn gpu_an_origin_shift_keeps_every_patch_and_its_light() {
    let Some(mut r) = renderer() else {
        return;
    };
    let mut scene = walled().0;
    let mut view = ssil::view(&r);
    frames(&mut r, &mut view, &scene, &above(), SETTLED);
    let before = patches(&r, &view);
    let by = scene.shift_origin(glam::IVec3::new(1, 0, -1));
    assert!(by.length() > 100.0);
    let mut cam = above();
    cam.position += by;
    frames(&mut r, &mut view, &scene, &cam, 64);
    let after = patches(&r, &view);
    let grown = after.len() - before.len();
    assert!(
        grown * 50 < before.len(),
        "{} to {}",
        before.len(),
        after.len()
    );
    let sum = |all: &[Patch]| all.iter().map(Patch::irradiance).sum::<Vec3>().x;
    let (was, now) = (sum(&before), sum(&after));
    assert!((now - was).abs() < 0.03 * was, "{was} to {now}");
}
