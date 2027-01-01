//! A still scene's patches rest once settled, and wake as soon as their light changes.

mod slow;

use super::bounce::closed;
use super::light::LIT;
use super::rings::wide;
use super::screen::{room, WHITE};
use super::*;

/// Past the 256 frames a patch's light stands for at most.
const AT_REST: u32 = 480;

/// A frame's rays, counted by the frame it reads them back in.
fn rays(r: &mut Renderer, view: &mut RenderView, scene: &Scene, cam: &Camera) -> u64 {
    let wait = wgpu::PollType::wait_indefinitely();
    r.device.poll(wait).unwrap();
    frames(r, view, scene, cam, 1);
    r.frame_counters.surface_cache_rays
}

/// A closed room, a door across its middle: a lamp on the camera's side, a far dimmer one past it.
fn halves() -> Scene {
    let mut scene = closed(0.0, Vec3::new(8.0, 3.0, 5.0), WHITE);
    for (x, intensity) in [(2.0, 8.0), (-2.0, 0.1)] {
        let lamp = ssil::lamp(&mut scene, Vec3::new(x, 2.0, 0.0), intensity);
        let mut light = scene.world.light_mut(lamp).unwrap();
        (light.range, light.cast_shadows) = (8.0, true);
    }
    let door = (Vec3::new(0.0, 1.5, 0.0), Vec3::new(0.2, 3.0, 5.0));
    let door = ssil::block(&mut scene, "door", door, WHITE);
    scene.world.set_static(door, false);
    scene
}

fn move_to(scene: &mut Scene, name: &str, at: Vec3) {
    let id = scene.find_entity_by_name(name).unwrap();
    scene.world.transform_mut(id).unwrap().position = at;
}

/// `change`s a room at rest: nine tenths of its rays are back within eight frames.
fn wakes(name: &str, change: impl Fn(&mut Scene)) {
    let Some(mut r) = renderer() else {
        return;
    };
    let mut scene = halves();
    let cam = Camera::new(Vec3::new(3.8, 1.5, 0.0), 180.0, 0.0);
    let mut view = wide(&r);
    frames(&mut r, &mut view, &scene, &cam, 160);
    let mut four =
        |view: &mut RenderView, scene: &Scene| [0; 4].map(|_: u64| rays(&mut r, view, scene, &cam));
    let mean = |all: [u64; 4]| all.iter().sum::<u64>() as f32 / 4.0;
    let full = mean(four(&mut view, &scene));
    for _ in 0..AT_REST / 4 {
        four(&mut view, &scene);
    }
    let still = four(&mut view, &scene);
    change(&mut scene);
    let woken = [(); 3].map(|_| four(&mut view, &scene));
    eprintln!("[surface cache] {name}: {full} rays, still {still:?}, then {woken:?}");
    assert!(mean(still) < 0.65 * full, "{still:?} of {full}");
    let [least, most] = [still.iter().min(), still.iter().max()].map(|n| *n.unwrap() as f32);
    assert!(most < 1.1 * least, "in turns: {still:?}");
    assert!(mean(woken[1]) > 0.9 * full, "{woken:?} of {full}");
}

#[test]
fn gpu_a_still_room_traces_fewer_rays_and_all_again_when_a_lamp_goes_out() {
    wakes("lamp out", |scene| {
        let lamp = scene.find_entity_by_name("Lamp").unwrap();
        scene.world.set_light(lamp, None);
    });
}

#[test]
fn gpu_a_still_room_traces_fewer_rays_and_all_again_when_a_door_opens() {
    wakes("door open", |scene| {
        move_to(scene, "door", Vec3::new(0.0, 50.0, 0.0));
    });
}

/// A metre in, of the lit half.
#[test]
fn gpu_a_still_room_traces_fewer_rays_and_all_again_when_a_wall_moves() {
    wakes("wall moved", |scene| {
        move_to(scene, "z lo", Vec3::new(0.0, 1.5, -1.6));
    });
}

#[test]
fn gpu_a_patch_at_rest_that_comes_into_view_wakes() {
    let Some(mut r) = renderer() else {
        return;
    };
    let scene = room(true, WHITE);
    let mut view = wide(&r);
    frames(&mut r, &mut view, &scene, &ssil::eye(0.0), AT_REST);
    // At the wall behind it.
    let back = Camera::new(Vec3::new(0.0, 1.5, -5.0), 90.0, 0.0);
    let whole = |p: &Patch| p.variance[3] >= 256.0;
    let was = slots(&r, &view);
    frames(&mut r, &mut view, &scene, &back, 64);
    let now = slots(&r, &view);
    let both = was.iter().zip(&now);
    let came = both.filter(|(w, n)| {
        (w.cell, w.side) == (n.cell, n.side) && w.seen == 0 && n.seen > 0 && whole(w)
    });
    let came: Vec<_> = came.map(|(_, n)| whole(n)).collect();
    eprintln!("[surface cache] {} came into view", came.len());
    assert!(came.len() > 20, "{}", came.len());
    assert!(came.iter().all(|whole| !whole), "{came:?}");
}
