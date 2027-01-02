//! What becomes of a waiting noise as the World changes under it.

use super::*;
use HearingMode::Paths;

/// A noise waits for a bot in the next room.
fn waiting() -> (Level, u32, u32) {
    let mut level = Level::new(2);
    let bot = level.bot(15.0, 5.0, Paths, 60.0);
    let gun = level.scene.add_entity("gun".to_string());
    level.noise(5.0, 8.0, Some(gun));
    (level, bot, gun)
}

fn destroy(level: &mut Level, id: u32) {
    // In Play the scripts' teardown takes it, which no test here has.
    level.scene.set_playing(false);
    level.scene.destroy_entity(id);
}

fn state(level: &Level) -> Vec<u8> {
    let mut out = Vec::new();
    level.noises.write_state(&mut out);
    out
}

#[test]
fn a_destroyed_instigator_leaves_a_noise_nobody_made() {
    let (mut level, bot, gun) = waiting();
    destroy(&mut level, gun);
    let heard = level.tick();
    assert_eq!((heard.len(), heard[0].0, heard[0].1.target), (1, bot, None));
}

#[test]
fn a_perceiver_gone_or_switched_off_hears_nothing() {
    let (mut level, bot, _) = waiting();
    level.scene.world.set_active(bot, false);
    assert!(level.tick().is_empty());
    let (mut level, bot, _) = waiting();
    destroy(&mut level, bot);
    assert!(level.tick().is_empty() && level.noises.is_empty());
}

#[test]
fn one_that_left_before_its_turn_is_heard_from_where_it_is() {
    let mut level = Level::new(1);
    let bot = level.bot(5.0, 2.0, Paths, 10.0);
    level.noise(5.0, 8.0, None);
    level.scene.world.transform_mut(bot).unwrap().position.z = 20.0;
    assert!(level.tick().is_empty());
}

#[test]
fn its_makers_own_hierarchy_does_not_hear_it() {
    let mut level = Level::new(2);
    let bot = level.bot(15.0, 5.0, Paths, 60.0);
    let gun = level.scene.add_entity("gun".to_string());
    level.scene.set_parent(gun, Some(bot)).unwrap();
    level.noise(5.0, 8.0, Some(gun));
    assert!(level.noises.is_empty());
}

#[test]
fn a_floating_origin_shift_moves_it_with_the_world() {
    let (mut level, bot, gun) = waiting();
    let by = Vec3::new(-1024.0, 0.0, 2048.0);
    level.scene.world.transform_mut(bot).unwrap().position += by;
    level.noises.shift_origin(by);
    level.offset = -by;
    let heard = level.tick();
    assert_eq!((heard.len(), heard[0].1.target), (1, Some(gun)));
    let info = &heard[0].1.info;
    assert!(info.position.distance(Vec3::new(5.0, 1.5, 8.0) + by) < 1e-3);
    let door = Vec3::new(10.0, 1.5, DOOR_Z) + by;
    assert!(info.via.unwrap().distance(door) < 1e-3, "{:?}", info.via);
}

#[test]
fn a_replaced_bake_starts_its_search_again() {
    let (mut level, _, _) = waiting();
    let first = &mut level.noises;
    first.waiting[0].searching = true;
    first.search.begin(&level.net, Vec3::ZERO, &[], 1.0);
    level.scene.sound_paths = Some(rooms(2));
    level.follow();
    let heard = level.tick();
    assert!(heard[0].1.info.via.is_some(), "by the new one's door");
}

#[test]
fn a_door_that_swings_while_it_is_answered_starts_its_search_again() {
    for open in [true, false] {
        let (mut level, _, _) = waiting();
        level.door(10.0, !open);
        let from = Vec3::new(5.0, 1.5, 8.0);
        let net = &level.net;
        let clear = |a, b| !is_walled(a, b) && !net.is_shut_between(a, b);
        let seen = net.seen_from(from, 8, &clear);
        let first = &mut level.noises;
        first.waiting[0].searching = true;
        first.search.begin(&level.net, from, &seen, 60.0);
        assert!(first.search.go_on(&level.net, usize::MAX));
        level.door(10.0, open);
        let heard = level.tick();
        assert_eq!(heard[0].1.info.via.is_some(), open);
    }
}

#[test]
fn the_state_follows_what_waits_and_clearing_drops_it() {
    let (mut level, _, _) = waiting();
    let one = state(&level);
    level.noise(5.5, 8.0, None);
    assert!(state(&level).starts_with(&one) && state(&level).len() > one.len());
    level.noises.clear();
    assert!(state(&level).is_empty());
    assert!(level.tick().is_empty());
}
