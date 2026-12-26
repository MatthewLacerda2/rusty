//! A corridor that turns twice: only its four end panels send light back, each in sight of the
//! next alone, and the sun reaches the first.

use super::*;
use crate::postfx::effects::surface_cache::uniform::BOUNCES;

fn corridor() -> Scene {
    let mut scene = dark();
    let mut wall = |name, lo: [f32; 3], hi: [f32; 3], colour| {
        let (lo, hi) = (Vec3::from(lo), Vec3::from(hi));
        ssil::block(&mut scene, name, ((lo + hi) / 2.0, hi - lo), colour);
    };
    wall("floor below", [-1.0, -0.4, -1.0], [13.0, 0.0, 9.0], BLACK);
    wall("roof", [2.5, 2.0, -1.0], [13.0, 2.4, 9.0], BLACK);
    wall("south", [0.0, 0.0, -0.4], [6.4, 2.0, 0.0], BLACK);
    wall("north", [-0.4, 0.0, 2.0], [4.0, 2.0, 8.4], BLACK);
    wall("inner", [6.0, 0.0, 2.0], [12.4, 2.0, 6.0], BLACK);
    wall("outer", [6.0, 0.0, 8.0], [12.4, 2.0, 8.4], BLACK);
    let white = [0.9; 3];
    wall("first", [-0.4, 0.0, 0.0], [0.0, 2.0, 2.0], white);
    wall("second", [6.0, 0.0, 0.0], [6.4, 2.0, 2.0], white);
    wall("third", [4.0, 0.0, 8.0], [6.0, 2.0, 8.4], white);
    wall("last", [12.0, 0.0, 6.0], [12.4, 2.0, 8.0], white);
    let sun = sun(&mut scene, Vec3::new(-1.0, -0.5, 0.0));
    scene.world.light_mut(sun).unwrap().intensity = 100.0;
    scene
}

/// The camera sees the last panel alone.
#[test]
fn gpu_a_wall_only_the_third_bounce_reaches_is_lit_and_dark_when_held_to_two() {
    let Some(mut r) = renderer() else {
        return;
    };
    let scene = corridor();
    let cam = Camera::new(Vec3::new(8.0, 1.0, 7.0), 0.0, 0.0);
    let mut lit = |bounces| {
        BOUNCES.set(bounces);
        let mut view = ssil::view(&r);
        frames(&mut r, &mut view, &scene, &cam, 2 * SETTLED);
        BOUNCES.set(3.0);
        let held = slots(&r, &view);
        [
            (0.0, Vec3::X),
            (6.0, Vec3::NEG_X),
            (8.0, Vec3::NEG_Z),
            (12.0, Vec3::NEG_X),
        ]
        .map(|(at, faces)| {
            let on = |p: &&Patch| p.faces(faces) && (p.at().dot(faces.abs()) - at).abs() < 0.1;
            let all: Vec<f32> = held.iter().filter(on).map(|p| p.irradiance().x).collect();
            assert!(all.len() >= 8, "{} on the panel at {at}", all.len());
            all.iter().sum::<f32>() / all.len() as f32
        })
    };
    let (two, all) = (lit(2.0), lit(3.0));
    eprintln!("[surface cache] the four panels: held to two {two:?}, not {all:?}");
    assert!(two[1] > 0.0 && two[2] > 0.0, "the first and second bounce");
    assert_eq!(two[3], 0.0, "no third");
    assert!(all[3] > 0.001 * all[2], "the third: {}", all[3]);
}
