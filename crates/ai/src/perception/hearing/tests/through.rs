//! What a wall between lets a perceiver hear, by what it is made of.

use super::super::RAYS;
use super::*;
use HearingMode::Paths;

const CONCRETE: (f32, f32) = (1.0, 1.0);
const GLASS: (f32, f32) = (0.25, 0.02);

/// Whether a noise at 7 is heard at 13, straight across the wall at 10, far from its doorway
/// or through it.
fn across(level: &mut Level, z: f32, range: f32) -> bool {
    let bot = level.bot(13.0, z, Paths, range);
    level.noise(7.0, z, None);
    let heard = level.tick();
    level.scene.world.set_ai_perception(bot, None);
    assert!(heard.iter().all(|(_, u)| u.info.via.is_none()), "{heard:?}");
    !heard.is_empty()
}

fn shut(n: usize) -> Level {
    let mut level = Level::new(n);
    level.door(10.0, false);
    level
}

#[test]
fn glass_lets_it_through_where_a_metre_of_concrete_does_not() {
    let mut level = shut(2);
    // 6 m sound as 7.87 through 2 cm of glass, as 68.2 through a metre of concrete.
    for (wall, short, far) in [(GLASS, 7.8, 7.9), (CONCRETE, 68.0, 68.5)] {
        level.wall = wall;
        assert!(!across(&mut level, 8.0, short), "{wall:?}");
        assert!(across(&mut level, 8.0, far), "{wall:?}");
    }
}

#[test]
fn a_shut_door_before_a_window_still_counts_whole() {
    let mut level = shut(3);
    level.wall = GLASS;
    let along = |level: &mut Level, range: f32| {
        // Through the doorway at 10, then the glass of the wall at 20.
        let bot = level.bot(25.0, 3.5, Paths, range);
        level.noise(9.0, 1.9, None);
        let heard = level.tick().len();
        level.scene.world.set_ai_perception(bot, None);
        heard
    };
    // 16.08 m: as 46.2 with the door whole and the glass's 2 cm; the glass alone, as 21.
    assert_eq!(along(&mut level, 45.0), 0);
    assert_eq!(along(&mut level, 47.0), 1);
}

#[test]
fn the_wall_is_asked_once_and_only_where_nothing_else_is_heard() {
    let mut level = Level::new(2);
    let asked = |level: &mut Level, z: f32, range: f32| {
        level.asked.set(0);
        level.bot(13.0, z, Paths, range);
        level.noise(7.0, z, None);
        level.tick();
        level.scene = Level::new(2).scene;
        level.follow();
        level.asked.get()
    };
    assert_eq!(asked(&mut level, DOOR_Z, 60.0), 0, "a clear line");
    assert_eq!(asked(&mut level, 8.0, 60.0), 0, "the way round");
    assert_eq!(asked(&mut level, 8.0, 5.9), 0, "too far for any wall");
    assert_eq!(asked(&mut level, 8.0, 6.1), 1);
}

#[test]
fn its_rays_are_the_ticks_too() {
    let mut level = shut(2);
    for k in 0..64 {
        let (x, z) = (11.0 + (k % 8) as f32, 3.5 + (k / 8) as f32 * 0.4);
        level.bot(x, z, Paths, 20.0);
    }
    for _ in 0..20 {
        level.noise(5.0, 8.0, None);
    }
    while !level.noises.is_empty() {
        level.tick();
        let cast = level.rays.take();
        assert!(cast < RAYS + 100, "{cast}");
    }
    assert!(level.asked.get() > RAYS);
}
