//! Patches where rays land: made and kept for those, and never at a pixel's cost.

use super::*;
use crate::postfx::effects::surface_cache::targets::POOL;
use crate::postfx::effects::surface_cache::KEEP;
use std::collections::BTreeSet;

const ROOM: Vec3 = Vec3::new(8.0, 3.0, 8.0);

/// At one wall, from near it.
fn toward(yaw: f32) -> Camera {
    Camera::new(Vec3::new(0.0, 1.5, 0.0), yaw, 0.0)
}

fn met(all: &[Patch]) -> usize {
    all.iter().filter(|p| p.met > 0 && p.seen == 0).count()
}

fn keys(all: &[Patch], since: u32) -> BTreeSet<([i32; 3], u32)> {
    let seen = all.iter().filter(|p| p.seen > since);
    seen.map(|p| (p.cell, p.side)).collect()
}

#[test]
fn gpu_rays_make_patches_behind_the_camera_and_give_up_those_none_meets() {
    let Some(mut r) = renderer() else {
        return;
    };
    let mut scene = closed(0.0, ROOM, [0.5; 3]);
    let lamp = Vec3::new(0.0, 2.0, 0.0);
    ssil::lamp(&mut scene, lamp, 4.0);
    let mut view = ssil::view(&r);
    frames(&mut r, &mut view, &scene, &toward(0.0), 1);
    assert_eq!(
        met(&slots(&r, &view)),
        0,
        "a ray's patch is the next frame's"
    );
    frames(&mut r, &mut view, &scene, &toward(0.0), 2 * SETTLED);
    let held = slots(&r, &view);
    let behind = |p: &&Patch| p.faces(Vec3::X) && p.at().x < -3.9 && p.irradiance().x > 0.0;
    let count = held.iter().filter(behind).count();
    // 16 by 6 cells.
    eprintln!(
        "[surface cache] {count} on the wall behind, {} by rays",
        met(&held)
    );
    assert!(count >= 90, "{count} on the wall behind the camera");
    let used = held.iter().filter(|p| p.blended > 0);
    let every: BTreeSet<_> = used.clone().map(|p| (p.cell, p.side)).collect();
    assert_eq!(every.len(), used.count(), "a patch held twice");
    // Nothing for a ray to meet.
    for id in scene.world.ids_with_mesh() {
        scene.world.transform_mut(id).unwrap().position.y -= 500.0;
    }
    frames(&mut r, &mut view, &scene, &toward(0.0), KEEP + 2);
    r.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    frames(&mut r, &mut view, &scene, &toward(0.0), 1);
    assert_eq!(r.frame_counters.surface_cache_patches, 0);
}

/// The view's own patches, then half as many more: far fewer than the rays ask for.
#[test]
fn gpu_a_ray_takes_no_slot_a_pixel_wants_or_holds() {
    let Some(mut r) = renderer() else {
        return;
    };
    let scene = closed(0.0, ROOM, [0.5; 3]);
    let mut run = |size: Option<u32>| {
        let was = POOL.replace(size.unwrap_or(POOL.get()));
        let mut view = ssil::view(&r);
        frames(&mut r, &mut view, &scene, &toward(0.0), 80);
        let first = keys(&slots(&r, &view), 0);
        let full = slots(&r, &view).iter().all(|p| p.blended > 0);
        frames(&mut r, &mut view, &scene, &toward(0.0), 40);
        assert_eq!(keys(&slots(&r, &view), 0), first, "still held");
        frames(&mut r, &mut view, &scene, &toward(180.0), 64);
        let second = keys(&slots(&r, &view), 120);
        POOL.set(was);
        (first, second, full)
    };
    let (first, second, _) = run(None);
    let size = first.len().max(second.len()) as u32 * 3 / 2;
    let (small_first, small_second, full) = run(Some(size));
    eprintln!("[surface cache] a view asks {}, of {size}", first.len());
    assert!(full, "the rays ask for the rest");
    assert_eq!(small_first, first, "the first view's");
    assert_eq!(
        small_second, second,
        "a view turned to finds the rays' slots"
    );
}
