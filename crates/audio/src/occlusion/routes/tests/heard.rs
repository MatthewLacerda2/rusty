use super::*;
use crate::mix::Shot;
use crate::occlusion::routes::{BEND_LOSS, BEND_OCTAVES};
use crate::occlusion::{OCCLUDED_CUTOFF, OCCLUDED_GAIN};
use crate::recording::RecordingBackend;

const DOOR: Vec3 = Vec3::new(10.0, 1.0, 2.0);

#[test]
fn a_voice_behind_a_wall_is_heard_from_the_doorway_and_through_the_wall_as_well() {
    let mut level = Level::new(&[2.0]);
    level.play();
    let mix = level.tick();
    assert_eq!(level.route().unwrap(), [DOOR]);
    let (ear, at) = (level.ear, level.at);
    let rolloff = |d: f32| 1.0 - (d - 1.0) / 59.0;
    let wall = rolloff(ear.distance(at)) * OCCLUDED_GAIN;
    let bent = (DOOR - ear).angle_between(at - DOOR) / std::f32::consts::PI;
    let route = rolloff(ear.distance(DOOR) + DOOR.distance(at));
    let route = route * 10.0_f32.powf(-BEND_LOSS * bent / 20.0);
    assert!((mix.gain - wall - route).abs() < 1e-4, "{mix:?}");
    let pan = |to: Vec3| (to - ear).normalize().z;
    let mean = (pan(at) * wall + pan(DOOR) * route) / (wall + route);
    assert!((mix.pan - mean).abs() < 1e-4, "{mix:?} {mean}");
    assert!(
        (mix.direction.x - mix.pan).abs() < 1e-4,
        "3D headphones too"
    );
    let cutoff = 22_000.0 * (-BEND_OCTAVES * bent).exp2();
    assert!(
        (mix.low_pass / cutoff - 1.0).abs() < 1e-3,
        "the louder's: {mix:?}"
    );
    let info = (level.maestro).voice_info(1, &level.source, at, &level.listener());
    assert_eq!((info.spatial.gain, info.spatial.pan), (mix.gain, mix.pan));
    assert!((info.route_share - route / (wall + route)).abs() < 1e-4);
    let length = ear.distance(DOOR) + DOOR.distance(at);
    assert!((info.route_length - length).abs() < 1e-3);
}

#[test]
fn the_wall_leads_when_the_way_round_is_far() {
    let mut level = Level::new(&[2.0]);
    (level.ear, level.at) = (Vec3::new(9.0, 1.0, 9.5), Vec3::new(11.0, 1.0, 9.5));
    level.source.final_distance = 20.0;
    level.play();
    let mix = level.tick();
    assert!(mix.low_pass < OCCLUDED_CUTOFF * 1.001, "{mix:?}");
    assert!(mix.pan.abs() < 0.5, "the wall's side: {mix:?}");
}

#[test]
fn a_shot_is_right_from_its_first_sample() {
    let mut level = Level::new(&[2.0]);
    let (backend, rec) = RecordingBackend::new();
    level.maestro.set_backend(backend);
    level.maestro.listen_from(level.ear);
    level.maestro.env.listener = level.listener();
    let mut shot = Shot::new("shot.ogg", level.at.to_array());
    shot.rolloff.max_distance = 60.0;
    level.maestro.play_at(&shot, 0, 0);
    let first = rec.borrow().plays[0].1.mix;
    level.push();
    let rec = rec.borrow();
    let later = rec.current(rec.last_voice()).unwrap();
    assert!(first.pan < -0.1, "towards the doorway: {first:?}");
    assert!((first.pan - later.pan).abs() < 1e-4, "{first:?} {later:?}");
    assert!((first.gain - later.gain).abs() < 1e-4);
    assert!((first.low_pass / later.low_pass - 1.0).abs() < 1e-3);
}

#[test]
fn wall_and_route_are_never_louder_than_no_wall() {
    let mut level = Level::new(&[2.0]);
    // Just past the jamb: the way round is hardly longer than the way through.
    (level.ear, level.at) = (Vec3::new(8.0, 1.0, 2.6), Vec3::new(12.0, 1.0, 2.6));
    level.play();
    let mix = level.tick();
    assert!(
        mix.low_pass < 22_000.0 && level.route().is_some(),
        "{mix:?}"
    );
    let clear = 1.0 - (4.0 - 1.0) / 59.0;
    assert!((mix.gain - clear).abs() < 1e-4, "{mix:?} {clear}");
}

#[test]
fn no_route_leaves_the_voice_to_the_bit_as_with_no_paths() {
    let inside = Vec3::new(5.0, 1.0, 5.0);
    let outside = [
        (inside + Vec3::Y * 40.0, "above"),
        (inside - Vec3::Z * 40.0, "outside"),
    ];
    for (ear, what) in outside {
        let run = |mut level: Level| {
            level.ear = ear;
            level.source.final_distance = 200.0;
            level.play();
            level.ticks(20)
        };
        let (with, without) = (run(Level::new(&[2.0])), run(Level::bare(&[2.0])));
        assert_eq!(with, without, "{what}");
        assert!(with[0].gain < 0.5, "{what}: muffled");
    }
    let mut clear = Level::new(&[2.0]);
    clear.at = Vec3::new(2.0, 1.0, 8.0);
    clear.play();
    let mix = clear.ticks(3)[2];
    assert_eq!((clear.rays.get(), clear.route()), (0, None), "in sight");
    let mut bare = Level::bare(&[2.0]);
    bare.at = clear.at;
    bare.play();
    assert_eq!(mix, bare.ticks(3)[2]);
}

#[test]
fn a_half_3d_voice_keeps_its_2d_half_once() {
    let mut level = Level::new(&[2.0]);
    level.source.spatial_blend = 0.5;
    level.play();
    let mix = level.tick();
    let clear = 0.5 + 0.5 * (1.0 - (level.ear.distance(level.at) - 1.0) / 59.0);
    assert!(mix.gain <= clear + 1e-5, "{mix:?} {clear}");
}
