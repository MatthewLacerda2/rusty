//! What came late: the listener into a zone, a scene into a search, the open door past a shut one.

use super::*;

#[test]
fn a_shot_after_the_listener_walks_into_a_zone_has_its_route_at_once() {
    let mut level = Level::new(&[2.0]);
    level.ear = Vec3::new(5.0, 1.0, -2.0);
    level.play();
    assert_eq!(level.route(), None, "outside every zone");
    level.maestro.stop_source(1, [0.0; 3], 0, false);
    level.ear.z = 1.0;
    level.play();
    assert_eq!(level.route(), Some(vec![Vec3::new(10.0, 1.0, 2.0)]));
}

#[test]
fn a_scene_that_comes_while_the_search_is_made_leaves_the_last_one_serving() {
    // So many points that a tick does not finish it.
    let spots: Vec<f32> = (0..120).map(|k| 2.0 + k as f32 * 0.05).collect();
    let (here, next) = (paths(0.0, &spots), paths(60.0, &[2.0]));
    let mut level = Level::bare(&[2.0]);
    level.maestro.routes_mut().net_mut().follow(&[&here]);
    level.play();
    level.ear.x += 1.5;
    level.push();
    let searches = level.maestro.routes_mut().ear.searches();
    assert_eq!(searches, 1, "the second is being made");
    level.maestro.routes_mut().net_mut().follow(&[&here, &next]);
    level.push();
    assert_eq!(level.maestro.routes_mut().ear.searches(), 1);
    level.play();
    assert!(level.route().is_some());
}

#[test]
fn a_voice_beside_a_wide_shut_door_finds_the_open_one() {
    let mut level = Level::new(&[6.5, 7.0, 8.0, 8.5, 2.0]);
    for (id, z) in [(1, 6.7), (2, 7.5), (3, 8.3)] {
        level.door(id, false, z);
    }
    (level.ear, level.at) = (Vec3::new(5.0, 1.0, 5.3), Vec3::new(11.0, 1.0, 5.6));
    level.play();
    let route = level.route().expect("by the open door");
    assert_eq!(route[0].z, 2.0);
}
