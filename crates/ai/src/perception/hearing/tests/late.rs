//! A noise answered after the call it was reported in, when more was learnt since.

use super::*;
use crate::perception::{forget, report_damage, settle};
use rusty_components::{Known, Sense};
use HearingMode::{Paths, Radius};

/// A bot in the next room, and who makes the noises.
fn level() -> (Level, u32, u32) {
    let mut level = Level::new(2);
    let bot = level.bot(15.0, 5.0, Paths, 60.0);
    let gun = level.scene.add_entity("gun".to_string());
    (level, bot, gun)
}

fn hit(level: &mut Level, bot: u32, by: u32) {
    let struck = report_damage(
        &mut level.scene,
        bot,
        Some(by),
        Vec3::ZERO,
        (25.0, "bullet"),
    );
    assert_eq!(struck, Some(bot));
}

fn known(level: &Level, bot: u32, of: u32) -> Option<Known> {
    let p = level.scene.world.ai_perception(bot).unwrap();
    p.memory.known.get(&of).cloned()
}

fn sense(level: &Level, bot: u32, of: u32) -> Option<Sense> {
    known(level, bot, of).map(|k| k.sense)
}

#[test]
fn a_hit_after_it_in_the_tick_stands_and_one_before_does_not() {
    let (mut level, bot, gun) = level();
    level.noise(5.0, 8.0, Some(gun));
    hit(&mut level, bot, gun);
    let senses: Vec<_> = level.tick().iter().map(|(_, u)| u.info.sense).collect();
    assert_eq!(senses, [Sense::Damage, Sense::Hearing], "both are told");
    let stands = known(&level, bot, gun).unwrap();
    assert_eq!((stands.sense, stands.amount), (Sense::Damage, 25.0));

    hit(&mut level, bot, gun);
    level.noise(5.0, 8.0, Some(gun));
    level.tick();
    assert_eq!(sense(&level, bot, gun), Some(Sense::Hearing));
}

#[test]
fn of_two_noises_about_a_hit_the_later_one_stands() {
    let (mut level, bot, gun) = level();
    level.noise(5.0, 8.0, Some(gun));
    hit(&mut level, bot, gun);
    level.noise(4.0, 8.0, Some(gun));
    level.door(10.0, false);
    // Only the first is in reach, through the wall: 29.9 m, the second 32.6.
    let mut p = level.scene.world.ai_perception_mut(bot).unwrap();
    p.hearing_range = 31.0;
    drop(p);
    assert_eq!(level.tick().len(), 2, "the hit and the first");
    assert_eq!(sense(&level, bot, gun), Some(Sense::Damage));
}

#[test]
fn a_target_forgotten_since_stays_forgotten() {
    for all in [false, true] {
        let (mut level, bot, gun) = level();
        level.noise(5.0, 8.0, Some(gun));
        forget(&mut level.scene, bot, (!all).then_some(gun));
        assert_eq!(level.tick().len(), 1, "its update is told");
        assert_eq!(known(&level, bot, gun), None);
        level.noise(5.0, 8.0, Some(gun));
        level.tick();
        assert_eq!(sense(&level, bot, gun), Some(Sense::Hearing));
    }
}

#[test]
fn a_target_seen_and_lost_since_is_where_it_was_seen() {
    let (mut level, bot, gun) = level();
    level.noise(5.0, 8.0, Some(gun));
    let mut p = level.scene.world.ai_perception_mut(bot).unwrap();
    settle(&mut p, &[(gun, Vec3::X)].into(), 0.1);
    settle(&mut p, &[].into(), 0.1);
    drop(p);
    level.tick();
    let stands = known(&level, bot, gun).unwrap();
    assert_eq!((stands.sense, stands.position), (Sense::Sight, Vec3::X));
}

#[test]
fn a_noise_heard_in_its_call_since_stands() {
    let (mut level, bot, gun) = level();
    level.noise(5.0, 8.0, Some(gun));
    let set = |level: &mut Level, mode| {
        let mut p = level.scene.world.ai_perception_mut(bot).unwrap();
        p.hearing_mode = mode;
    };
    set(&mut level, Radius);
    assert_eq!(level.noise(6.0, 8.0, Some(gun)), 1);
    set(&mut level, Paths);
    level.tick();
    assert_eq!(known(&level, bot, gun).unwrap().position.x, 6.0);
}

#[test]
fn one_noise_after_another_the_last_stands() {
    let (mut level, bot, gun) = level();
    level.noise(5.0, 8.0, Some(gun));
    level.noise(4.0, 8.0, Some(gun));
    assert_eq!(level.tick().len(), 2);
    assert_eq!(known(&level, bot, gun).unwrap().position.x, 4.0);
}
