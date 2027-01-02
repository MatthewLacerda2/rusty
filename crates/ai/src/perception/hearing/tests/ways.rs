//! Which way a noise is heard, how far off, and by which opening.

use super::*;
use HearingMode::{Paths, Radius};

/// Whether a noise at 5, 8 is heard at `x, z` within `range`, and by which opening.
fn heard(level: &mut Level, x: f32, z: f32, range: f32) -> Option<Option<Vec3>> {
    let bot = level.bot(x, z, Paths, range);
    assert_eq!(level.noise(5.0, 8.0, None), 0, "answered in the tick");
    let updates = level.tick();
    level.scene.world.set_ai_perception(bot, None);
    updates.first().map(|(id, u)| {
        assert_eq!((*id, updates.len()), (bot, 1));
        assert_eq!(u.info.position, Vec3::new(5.0, 1.5, 8.0), "where it was");
        assert_eq!((u.info.tag.as_str(), u.info.sensed), ("shot", true));
        u.info.via
    })
}

fn door(x: f32) -> Option<Option<Vec3>> {
    Some(Some(Vec3::new(x, 1.5, DOOR_Z)))
}

#[test]
fn in_its_own_room_it_is_heard_as_far_as_it_is() {
    let mut level = Level::new(1);
    assert_eq!(heard(&mut level, 1.0, 5.0, 5.1), Some(None));
    assert_eq!(heard(&mut level, 1.0, 5.0, 4.9), None);
}

#[test]
fn the_next_room_hears_it_by_the_open_door_and_barely_by_a_shut_one() {
    let mut level = Level::new(2);
    // 7.81 m to the door and 6.71 from it, two bends of 76.8° in all: 14.52 m sound as 26.2; the
    // wall's 10.4 m sound as 29.9.
    assert_eq!(heard(&mut level, 15.0, 5.0, 27.0), door(10.0));
    assert_eq!(heard(&mut level, 15.0, 5.0, 25.0), None);
    assert_eq!(
        heard(&mut level, 15.0, 5.0, 60.0),
        door(10.0),
        "not the wall"
    );
    level.door(10.0, false);
    assert_eq!(heard(&mut level, 15.0, 5.0, 28.0), None);
    assert_eq!(heard(&mut level, 15.0, 5.0, 31.0), Some(None), "the wall");
    level.door(10.0, true);
    assert_eq!(heard(&mut level, 15.0, 5.0, 27.0), door(10.0));
}

#[test]
fn a_shut_door_in_a_clear_line_muffles_as_a_wall_does() {
    let mut level = Level::new(2);
    let along = |level: &mut Level, range: f32| {
        level.bot(13.0, DOOR_Z, Paths, range);
        level.noise(7.0, DOOR_Z, None);
        let heard = level.tick().len();
        level.scene = Level::new(2).scene;
        level.follow();
        heard
    };
    assert_eq!(along(&mut level, 6.1), 1);
    level.door(10.0, false);
    assert_eq!(along(&mut level, 16.0), 0);
    assert_eq!(along(&mut level, 18.0), 1, "6 m over 0.35");
}

#[test]
fn two_rooms_away_it_comes_by_the_last_door() {
    let mut level = Level::new(3);
    assert_eq!(heard(&mut level, 25.0, 2.0, 40.0), door(20.0));
    level.door(20.0, false);
    assert_eq!(heard(&mut level, 25.0, 2.0, 40.0), None);
}

#[test]
fn a_floor_with_no_way_up_is_a_wall() {
    let mut level = Level::new(1);
    let bot = level.bot(5.0, 8.0, Paths, 20.0);
    for (range, hears) in [(12.0, 0), (12.9, 1)] {
        let mut p = level.scene.world.ai_perception_mut(bot).unwrap();
        // 4.5 m up: 12.86 through the floor.
        (p.hearing_range, p.eye_height) = (range, 6.0);
        drop(p);
        level.noise(5.0, 8.0, None);
        assert_eq!(level.tick().len(), hears, "{range}");
    }
}

#[test]
fn outside_every_zone_it_hears_straight_and_through_the_wall() {
    let mut level = Level::new(1);
    // In the open at z = 20, no wall between: straight.
    assert_eq!(heard(&mut level, 5.0, 20.0, 12.1), Some(None));
    // Behind the wall at x = 10, where no zone is.
    assert_eq!(heard(&mut level, 15.0, 8.0, 28.0), None);
    assert_eq!(heard(&mut level, 15.0, 8.0, 29.0), Some(None));
}

#[test]
fn a_radius_perceiver_hears_in_the_call_whatever_the_wall() {
    let mut level = Level::new(2);
    level.door(10.0, false);
    let bot = level.bot(15.0, 5.0, Radius, 11.0);
    assert_eq!(level.noise(5.0, 8.0, None), 1);
    assert!(level.noises.is_empty());
    let updates = drain_updates(&mut level.scene);
    assert_eq!((updates.len(), updates[0].0), (1, bot));
    assert_eq!(updates[0].1.info.via, None);
    assert_eq!(level.rays.get(), 0);
}
