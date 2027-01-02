use super::*;
use crate::postfx::effects::ssil::holds;

/// Closed, white but for a red side, a lamp and a crate in it.
fn closed() -> (Scene, Camera) {
    let mut scene = floor();
    scene.ambient_color = Vec3::ZERO;
    let mut wall = |name, at: [f32; 3], size: [f32; 3], colour| {
        ssil::block(&mut scene, name, (at.into(), size.into()), colour);
    };
    let white = [0.8; 3];
    wall("ground", [0.0, -0.05, -3.0], [6.8, 0.2, 6.8], white);
    wall("roof", [0.0, 3.1, -3.0], [6.8, 0.2, 6.8], white);
    wall("back", [0.0, 1.5, -6.2], [6.8, 3.4, 0.4], white);
    wall("front", [0.0, 1.5, 0.2], [6.8, 3.4, 0.4], white);
    wall("left", [-3.2, 1.5, -3.0], [0.4, 3.4, 6.8], [0.8, 0.1, 0.1]);
    wall("right", [3.2, 1.5, -3.0], [0.4, 3.4, 6.8], white);
    wall("crate", [1.0, 0.45, -4.8], [0.8; 3], white);
    let lamp = ssil::lamp(&mut scene, Vec3::new(-0.8, 2.0, -3.5), 20.0);
    let mut lamp = scene.world.light_mut(lamp).unwrap();
    (lamp.cast_shadows, lamp.range) = (true, 12.0);
    drop(lamp);
    let cam = Camera::new(Vec3::new(1.5, 1.6, -0.6), -100.0, -12.0);
    (scene, cam)
}

/// A sunlit wall that meets a sunlit floor.
fn corner() -> (Scene, Camera) {
    let cam = Camera::new(Vec3::new(0.0, 1.5, -2.0), -90.0, -15.0);
    (walled().0, cam)
}

/// All the pair lights by, and what the cache does.
fn mean_light(r: &mut Renderer, scene: &Scene, cam: &Camera, pair: bool) -> [Vec3; 2] {
    let mut view = ssil::view(r);
    frames(r, &mut view, scene, cam, SETTLED);
    let (mut all, mut cached) = (Vec3::ZERO, Vec3::ZERO);
    for _ in 0..4 {
        frames(r, &mut view, scene, cam, 4);
        let far: Vec3 = read(r, &view).iter().sum();
        cached += far;
        all += far;
        if pair {
            all += near(r, &view).iter().sum::<Vec3>();
        }
    }
    [all, cached].map(|sum| sum / (4 * ssil::W * ssil::H) as f32)
}

/// Added whole within a patch's reach, SSIL's light took the corner 8% over. On lavapipe it moves
/// neither by a thousandth, and patches of 0.5 m alone lie up to 3.4% off.
#[test]
fn gpu_a_room_and_a_corner_are_as_bright_with_both_as_by_the_finest_patches() {
    let Some(mut r) = renderer() else {
        return;
    };
    for (name, (mut scene, cam)) in [("room", closed()), ("corner", corner())] {
        patches_of(&mut scene, 0.25);
        let [finest, _] = mean_light(&mut r, &scene, &cam, false);
        patches_of(&mut scene, 0.5);
        ssil_on(&mut scene, true);
        let [pair, cached] = mean_light(&mut r, &scene, &cam, true);
        let over = |than: Vec3| pair.element_sum() / than.element_sum() - 1.0;
        let [added, off] = [cached, finest].map(over);
        eprintln!("[surface cache] {name}: SSIL adds {added}, {off} off the finest patches");
        assert!(added != 0.0 && added.abs() < 0.005, "{name}: {added}");
        assert!(off.abs() < 0.05, "{name}: {off}");
    }
}

/// SSIL reads the cache and gives it nothing.
#[test]
fn gpu_the_cache_lights_byte_for_byte_as_alone() {
    let Some(mut r) = renderer() else {
        return;
    };
    let (mut scene, cam) = corner();
    let [alone, beside] = [false, true].map(|on| {
        ssil_on(&mut scene, on);
        let mut view = ssil::view(&r);
        frames(&mut r, &mut view, &scene, &cam, 24);
        assert_eq!(holds(&view.post_fx), on);
        read(&r, &view)
    });
    assert!(alone.iter().any(|c| c.max_element() > 0.0));
    assert!(alone == beside);
}
