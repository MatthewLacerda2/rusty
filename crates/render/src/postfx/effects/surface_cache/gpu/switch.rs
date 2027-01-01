//! A hall's lamps switched at once: how fast its ceiling follows, patch by patch.

use super::rings::wide;
use super::*;

/// 60 m long and lit red from the floor up: its ceiling lies in three rings.
fn hall() -> (Scene, Vec<u32>) {
    let mut scene = floor();
    scene.ambient_color = Vec3::ZERO;
    let ground = scene.find_entity_by_name("floor").unwrap();
    let mut at = scene.world.transform_mut(ground).unwrap();
    (at.position, at.scale) = (Vec3::new(0.0, -0.1, -30.0), Vec3::new(30.0, 0.2, 60.0));
    drop(at);
    let mut wall = |name, at: [f32; 3], size: [f32; 3]| {
        ssil::block(&mut scene, name, (at.into(), size.into()), [0.7; 3]);
    };
    wall("roof", [0.0, 10.1, -30.0], [30.0, 0.2, 60.0]);
    wall("back", [0.0, 5.0, -60.1], [30.0, 10.0, 0.2]);
    wall("left", [-15.1, 5.0, -30.0], [0.2, 10.0, 60.0]);
    wall("right", [15.1, 5.0, -30.0], [0.2, 10.0, 60.0]);
    let lamps = (0..18).map(|i| {
        let at = Vec3::new(
            (i % 3) as f32 * 8.0 - 8.0,
            6.0,
            -5.0 - 10.0 * (i / 3) as f32,
        );
        let id = ssil::lamp(&mut scene, at, 30.0);
        let mut light = scene.world.light_mut(id).unwrap();
        (light.range, light.cast_shadows) = (14.0, true);
        light.color = RED;
        id
    });
    let lamps = lamps.collect();
    (scene, lamps)
}

const RED: Vec3 = Vec3::new(1.0, 0.2, 0.1);
/// As bright as [`RED`], all told.
const BLUE: Vec3 = Vec3::new(0.1, 0.2, 1.0);

/// Of the red light each of a ring's ceiling patches held, what is left over what it settles on:
/// the middle one's, and what all but one in twenty are under.
fn left(ring: u32, [was, now, end]: [&[Patch]; 3]) -> [f32; 2] {
    let ceiling = |p: &Patch| p.faces(Vec3::NEG_Y) && p.side / 6 == ring && p.blended > SETTLED;
    let same = |a: &Patch, b: &Patch| (a.cell, a.side) == (b.cell, b.side);
    let red = |p: &Patch| p.irradiance().x;
    let mut left: Vec<f32> = (was.iter().zip(now).zip(end))
        .filter(|((w, n), e)| ceiling(w) && same(w, n) && same(w, e) && red(w) > 2.0 * red(e))
        .map(|((w, n), e)| (red(n) - red(e)) / (red(w) - red(e)))
        .collect();
    assert!(left.len() > 50, "{} patches in ring {ring}", left.len());
    left.sort_by(f32::total_cmp);
    [left[left.len() / 2], left[left.len() * 19 / 20]]
}

fn followed(swap: bool, settle: u32) {
    let Some(mut r) = renderer() else {
        return;
    };
    let (mut scene, lamps) = hall();
    let cam = Camera::new(Vec3::new(0.0, 4.0, 0.0), -90.0, 5.0);
    let mut view = wide(&r);
    frames(&mut r, &mut view, &scene, &cam, settle);
    let was = slots(&r, &view);
    for id in lamps {
        if swap {
            scene.world.light_mut(id).unwrap().color = BLUE;
        } else {
            scene.world.set_light(id, None);
        }
    }
    let looks = [10, 20].map(|n| {
        frames(&mut r, &mut view, &scene, &cam, n);
        slots(&r, &view)
    });
    frames(&mut r, &mut view, &scene, &cam, 2 * SETTLED);
    let end = slots(&r, &view);
    // Settled for long, the third ring's hold what no camera sees, whose rays take turns anyway.
    let rings = if settle > 2 * SETTLED { 2 } else { 3 };
    for ring in 0..rings {
        let [at_10, at_30] = [0, 1].map(|i| left(ring, [&was, &looks[i], &end]));
        eprintln!(
            "[surface cache] swapped {swap}, ring {ring}: {at_10:?} left at 10, {at_30:?} at 30"
        );
        assert!(at_10[0] < 0.2 && at_10[1] < 0.35, "ring {ring}: {at_10:?}");
        assert!(at_30[0] < 0.08 && at_30[1] < 0.13, "ring {ring}: {at_30:?}");
    }
}

#[test]
fn gpu_a_hall_whose_lamps_go_out_darkens_evenly_in_every_ring() {
    followed(false, 2 * SETTLED);
}

#[test]
fn gpu_a_hall_whose_lamps_change_colour_loses_the_old_one_evenly_in_every_ring() {
    followed(true, 2 * SETTLED);
}

/// Its patches at rest: what they still trace tells them as soon.
#[test]
fn gpu_a_hall_settled_for_long_loses_the_old_colour_as_fast() {
    followed(true, 384);
}
