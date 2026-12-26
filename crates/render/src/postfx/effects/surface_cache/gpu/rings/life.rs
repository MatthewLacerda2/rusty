//! What survives, moves or starts over (`docs/testing.md`, *Lifecycle matrix*).

use super::*;

const CLOSE: f32 = 0.03;

/// The wall's light from up close, settled, and what a frame after `event` shows of it.
fn across(
    r: &mut Renderer,
    scene: &mut Scene,
    event: impl FnOnce(&mut Scene) -> Vec3,
) -> (f32, (f32, f32)) {
    let mut view = wide(r);
    let (cam, p) = (down(0.0), on_wall(-20.0));
    frames(r, &mut view, scene, &cam, LONG);
    let was = taken(r, &view, &cam, p).0.x;
    let by = event(scene);
    let mut moved = cam;
    moved.position += by;
    frames(r, &mut view, scene, &moved, 1);
    let (now, share) = taken(r, &view, &moved, p + by);
    (was, (now.x, share))
}

fn goes_on(what: &str, (was, (now, share)): (f32, (f32, f32))) {
    eprintln!("[surface cache] {what}: {was} to {now}, share {share}");
    assert!(share > 0.95, "{what}: {share}");
    assert!((now / was - 1.0).abs() < CLOSE, "{what}: {now} of {was}");
}

#[test]
fn gpu_an_origin_shift_moves_every_ring_with_the_world_and_no_frame_flashes() {
    let Some(mut r) = renderer() else {
        return;
    };
    let shift = |s: &mut Scene| s.shift_origin(glam::IVec3::new(3, 0, -5));
    goes_on("shifted", across(&mut r, &mut street(), shift));
    // As far as a kilometre-sized world is walked, and in one go.
    let shift = |s: &mut Scene| s.shift_origin(glam::IVec3::new(-40, 1, 40));
    goes_on("shifted far", across(&mut r, &mut street(), shift));
}

#[test]
fn gpu_an_additive_scene_joining_and_leaving_keeps_the_light() {
    let Some(mut r) = renderer() else {
        return;
    };
    let mut scene = street();
    let mut handle = 0;
    let joined = across(&mut r, &mut scene, |s| {
        s.open_loaded(None);
        let settings = s.settings();
        handle = s.join_loaded(None, "more.scene".into(), settings, &[], Default::default());
        Vec3::ZERO
    });
    goes_on("joined", joined);
    let left = across(&mut r, &mut scene, |s| {
        s.unload_scene(handle).expect("unloaded");
        Vec3::ZERO
    });
    goes_on("left", left);
}

/// Each leaves none of the light before it.
#[test]
fn gpu_play_stop_and_a_single_load_start_it_over() {
    let Some(mut r) = renderer() else {
        return;
    };
    let mut scene = street();
    for (what, playing) in [("Play", true), ("Stop", false)] {
        let (was, (_, share)) = across(&mut r, &mut scene, |s| {
            s.set_playing(playing);
            Vec3::ZERO
        });
        eprintln!("[surface cache] {what}: {was}, share {share}");
        assert!(was > 0.01 && share == 0.0, "{what}: {share}");
    }
    let (_, (_, share)) = across(&mut r, &mut scene, |s| {
        *s = street();
        Vec3::ZERO
    });
    assert_eq!(share, 0.0, "another scene");
}
