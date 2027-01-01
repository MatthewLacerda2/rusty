use super::*;

#[test]
fn a_scene_with_no_sound_paths_does_no_new_work() {
    let mut level = Level::bare(&[2.0]);
    level.play();
    level.ticks(5);
    assert!(level.maestro.source_occlusion(1) > 0.9);
    let routes = level.maestro.routes_mut();
    assert_eq!((routes.voices.len(), routes.ear.searches()), (0, 0));
    assert_eq!(level.rays.get(), 0);
}

#[test]
fn standing_still_costs_nothing_and_a_door_out_of_reach_neither() {
    let mut level = Level::new(&[2.0]);
    level.source.final_distance = 30.0;
    level.door(9, true, 8.0);
    level.play();
    level.ticks(3);
    let spent = |l: &mut Level| (l.rays.get(), l.maestro.routes_mut().ear.searches());
    let before = spent(&mut level);
    let mix = level.ticks(60)[59];
    assert_eq!(spent(&mut level), before);
    level.door(9, false, 8.0);
    assert_eq!(level.ticks(10)[9], mix, "over the wall, it moves nothing");
    assert_eq!(spent(&mut level), before);
}

#[test]
fn every_voice_gets_its_route_a_few_a_tick() {
    let mut level = Level::new(&[2.0]);
    level.door(1, false, 2.0);
    level.maestro.listen_from(level.ear);
    for id in 1..=20 {
        let at = Vec3::new(15.0, 1.0, 5.0 + id as f32 * 0.2).to_array();
        let source = level.source.clone();
        level.maestro.play_source(id, &source, at, 0);
    }
    assert!(level.maestro.live_routes().is_empty());
    level.door(1, true, 2.0);
    let counts: Vec<usize> = (0..3)
        .map(|_| {
            let ear = level.ear;
            level.maestro.occlude(ear, DT, |_| None);
            level.maestro.live_routes().len()
        })
        .collect();
    assert_eq!(counts, [3, 6, 9]);
}

#[test]
fn a_voice_that_starts_as_the_listener_is_moved_far_is_right_at_once() {
    let mut level = Level::new(&[2.0]);
    level.play();
    level.ticks(5);
    (level.ear, level.at) = (level.at, level.ear);
    level.play();
    let route = level.route().unwrap();
    assert_eq!(route, [Vec3::new(10.0, 1.0, 2.0)]);
    assert!(level.mix().gain > 0.5, "{:?}", level.mix());
}

#[test]
fn a_floating_origin_shift_changes_nothing_heard() {
    let mut level = Level::new(&[2.0]);
    level.door(1, true, 2.0);
    level.play();
    let before = level.ticks(5)[4];
    let rays = level.rays.get();
    let by = Vec3::new(-1024.0, 0.0, 2048.0);
    level.maestro.shift_origin(by);
    level.shift.set(-by);
    (level.ear, level.at) = (level.ear + by, level.at + by);
    let after = level.ticks(5)[4];
    assert!(
        (after.gain - before.gain).abs() < 1e-4,
        "{before:?} {after:?}"
    );
    assert!((after.pan - before.pan).abs() < 1e-4);
    assert_eq!(level.rays.get(), rays, "nothing looked for again");
}

#[test]
fn a_scene_streamed_out_under_a_playing_voice_fades_its_route() {
    let mut level = Level::bare(&[2.0]);
    let (here, next) = (paths(0.0, &[2.0]), paths(40.0, &[2.0]));
    let follow = |l: &mut Level, loaded: &[&Arc<SoundPaths>]| {
        l.maestro.routes_mut().net_mut().follow(loaded);
    };
    follow(&mut level, &[&here, &next]);
    level.play();
    let with = level.ticks(5)[4];
    follow(&mut level, &[&here]);
    assert_eq!(
        level.ticks(20)[19],
        with,
        "the other scene's leaving misses it"
    );
    follow(&mut level, &[]);
    let gone = level.ticks(30);
    assert!(gone[29].gain < with.gain, "{with:?} {:?}", gone[29]);
    assert!(gone[29].pan > 0.3, "the wall's side");
    assert!((gone[0].gain - with.gain).abs() < 0.06, "no step");
}

#[test]
fn stopping_every_voice_forgets_their_routes() {
    let mut level = Level::new(&[2.0]);
    level.play();
    level.tick();
    level.maestro.stop_all();
    let routes = level.maestro.routes_mut();
    assert!(routes.is_idle(false) && routes.ear.searches() == 0);
}
