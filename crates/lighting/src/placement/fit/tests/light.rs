use super::*;
use crate::placement::{LightFit, Spread};
use rusty_scene::lighting::probe::ProbeVolume;

fn lit(level: &FitScene, probes: &[Vec3]) -> LightFit {
    let mut volume = ProbeVolume::new();
    volume.replace_placed(probes.iter().copied());
    level.light(&volume)
}

fn nearest(fit: LightFit) -> Spread {
    fit.nearest.expect("points reached")
}

#[test]
fn one_probe_in_the_middle_is_as_far_as_its_room_is_wide() {
    let fit = lit(&one_room(), &[Vec3::ZERO]);
    assert_eq!(fit.reach.unreached, Some(0.0), "{fit:?}");
    let far = nearest(fit);
    let corner = HALF.length();
    assert!(
        far.worst <= corner && far.worst > corner - 1.0,
        "{far:?} of {corner}"
    );
}

#[test]
fn more_probes_stand_nearer() {
    let level = one_room();
    let one = nearest(lit(&level, &[Vec3::ZERO]));
    let spread = [-2.5, 2.5].map(|x| [-2.0, 2.0].map(|z| Vec3::new(x, 0.0, z)));
    let four = nearest(lit(&level, spread.as_flattened()));
    assert!(four.median < one.median && four.p95 < one.p95);
    let shoved = nearest(lit(&level, &[Vec3::new(4.0, 0.0, 3.0)]));
    assert!(
        shoved.median > one.median,
        "a corner is worse than the middle"
    );
}

#[test]
fn probes_behind_a_wall_or_far_off_reach_nothing() {
    let level = one_room();
    let behind = lit(&level, &[Vec3::X * 6.5]);
    assert_eq!(behind.reach.unreached, Some(1.0));
    assert_eq!(behind.nearest, None);
    let mostly_behind = lit(
        &level,
        &[
            Vec3::ZERO,
            Vec3::X * 5.7,
            Vec3::new(5.7, 0.0, 1.0),
            Vec3::new(5.7, 0.0, -1.0),
        ],
    );
    let share = mostly_behind.reach.unreached.expect("points");
    assert!(
        share > 0.1 && share < 0.9,
        "by that wall, the light leaks: {share}"
    );

    let mut scene = Scene::new();
    let half = Vec3::new(30.0, 0.5, 2.0);
    block(&mut scene, "Path", -half, half);
    let far = lit(&FitScene::of(&scene), &[Vec3::new(-29.0, 1.5, 0.0)]);
    let share = far.reach.unreached.expect("points");
    assert!(
        share > 0.8,
        "8 m of a 60 m path is lit from its end: {share}"
    );
}

#[test]
fn no_probe_reaches_nothing() {
    let none = lit(&one_room(), &[]);
    assert_eq!((none.reach.unreached, none.nearest), (Some(1.0), None));
}

#[test]
fn a_probe_at_no_place_lights_nothing_and_breaks_nothing() {
    let level = one_room();
    let lost = lit(&level, &[Vec3::NAN]);
    assert_eq!((lost.reach.unreached, lost.nearest), (Some(1.0), None));
    let mixed = lit(&level, &[Vec3::NAN, Vec3::ZERO]);
    assert_eq!(mixed, lit(&level, &[Vec3::ZERO]));
}
