use glam::Vec3;

use super::{bytes, level, rooms, shell, walk};
use crate::bake::sound::{bake_sound_paths, rebake, SoundInput};
use rusty_acoustics::Settings;
use rusty_scene::sound_paths::path_of;
use rusty_scene::Scene;

fn file(name: &str) -> String {
    let dir = rusty_test_support::temp::dir()
        .join("sound_bake")
        .join(name);
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("a.scene").to_string_lossy().into_owned()
}

fn door() -> Vec<super::Box3> {
    rooms(&[([0.0, 0.0], [4.0, 4.0]), ([0.0, 5.0], [4.0, 10.0])])
}

#[test]
fn the_same_scene_gives_the_same_bytes() {
    let scene = level(&door());
    assert_eq!(bytes(&scene), bytes(&scene));
}

#[test]
fn with_no_static_collider_there_is_no_file_and_the_line_says_so() {
    let path = file("empty");
    let mut scene = Scene::new();
    let settings = Settings::default();
    std::fs::write(path_of(&path), b"stale").unwrap();
    rusty_scene::sound_paths::load(&mut scene, &path);
    let r = bake_sound_paths(&mut scene, Some(&path), None, settings).unwrap();
    assert_eq!((r.zones, r.bytes), (0, 0));
    assert!(
        r.summary().contains("no static collider"),
        "{}",
        r.summary()
    );
    assert!(!path_of(&path).exists());
}

#[test]
fn with_no_floor_to_stand_on_the_air_is_kept_and_the_line_says_so() {
    let mut scene = level(&[([0.0, 0.0, 0.0], [0.2, 6.0, 0.2])]);
    let nav = walk(&scene);
    let path = file("no_floor");
    let r = bake_sound_paths(&mut scene, Some(&path), Some(&nav), Settings::default()).unwrap();
    assert!(r.zones >= 1 && r.points >= 1, "{r:?}");
    assert!(r.summary().contains("no navmesh floor"), "{}", r.summary());
}

#[test]
fn a_sealed_room_is_one_zone_that_opens_to_nothing() {
    let mut scene = level(&shell([5.0, 3.0, 4.0]));
    let nav = walk(&scene);
    let path = file("sealed");
    let r = bake_sound_paths(&mut scene, Some(&path), Some(&nav), Settings::default()).unwrap();
    let paths = scene.sound_paths.clone().unwrap();
    let inside = |z: &&rusty_acoustics::Zone| !z.open;
    assert_eq!(paths.zones.iter().filter(inside).count(), 1);
    assert_eq!((r.openings, r.found.sealed), (0, r.zones));
    assert!(r.summary().contains("open to no other"), "{}", r.summary());
    assert!(r.bytes > 0 && r.bytes == path_of(&path).metadata().unwrap().len());
}

/// Looks from every place a head can be in the air under `to`: all of it, when not `walked`.
fn all_see(boxes: &[super::Box3], to: Vec3, walked: bool) {
    use rusty_lighting::placement::spaces::{Cut, Spaces, CELL};
    let scene = level(boxes);
    let nav = walk(&scene);
    let settings = Settings::default();
    let input = SoundInput::gather(&scene, walked.then_some(&nav), settings);
    let cut = Cut {
        least_opening: settings.min_opening,
        least_space: settings.min_zone,
        ..Cut::of(CELL)
    };
    let spaces = Spaces::cut(&input.solids, &cut).unwrap();
    let (paths, _) = input.bake().unwrap();
    let points: Vec<usize> = (paths.zones.iter().flat_map(|z| &z.points))
        .filter(|p| p.gate.is_none())
        .filter_map(|p| spaces.cell_at(p.at))
        .chain(
            (0..spaces.openings.len())
                .flat_map(|o| super::super::mouths::spots(&spaces, o).concat()),
        )
        .collect();
    let mut looked = 0;
    for c in (0..spaces.cell_count()).filter(|&c| spaces.space_of(c).is_some()) {
        let at = spaces.centre(c);
        let inside = at.cmpgt(Vec3::ZERO).all() && at.cmplt(to).all();
        if inside && spaces.room(c) >= CELL {
            looked += 1;
            assert!(points.iter().any(|&p| spaces.sees(p, c)), "{at} sees none");
        }
    }
    assert!(looked > 1_000, "{looked}");
}

#[test]
fn every_place_a_head_can_be_sees_a_point_of_its_zone() {
    let mut all = door();
    all.push(([3.0, 0.0, 3.0], [5.0, 2.5, 5.0]));
    all.push(([13.0, 0.0, 6.0], [18.0, 1.5, 7.0]));
    // A thicket, so a few places in it see little of each other.
    all.extend((0..12).map(|k| {
        let (x, z) = (12.0 + (k % 4) as f32 * 1.6, 0.7 + (k / 4) as f32 * 1.5);
        let x = x + (k / 4) as f32 * 0.45;
        ([x, 0.0, z], [x + 0.6, 4.0, z + 0.4])
    }));
    all_see(&all, Vec3::new(20.0, 2.9, 10.0), true);
}

#[test]
fn niches_narrower_than_a_sample_are_seen_into_too() {
    let mut all = shell([20.0, 3.0, 2.5]);
    let pier = |k: i32| {
        let x = k as f32 * 1.5;
        ([x, 0.0, 1.5], [x + 0.75, 3.0, 2.5])
    };
    all.extend((0..14).map(pier));
    all_see(&all, Vec3::new(20.0, 2.0, 2.5), false);
}

#[test]
fn a_rebake_waits_for_a_change_and_keeps_what_was_asked() {
    let path = file("rebake");
    let mut scene = level(&door());
    let nav = walk(&scene);
    assert_eq!(
        rebake(&mut scene, &path, Some(&nav)),
        Ok(None),
        "it has none"
    );
    let asked = Settings {
        min_opening: 0.75,
        ..Settings::default()
    };
    bake_sound_paths(&mut scene, Some(&path), Some(&nav), asked).unwrap();
    assert_eq!(rebake(&mut scene, &path, Some(&nav)), Ok(None), "unchanged");
    let wall = scene.world.ids_with_collider()[0];
    scene.world.set_static(wall, false);
    let nav = walk(&scene);
    assert!(rebake(&mut scene, &path, Some(&nav)).unwrap().is_some());
    let from = &scene.sound_paths.as_ref().unwrap().from;
    assert_eq!(from.settings, asked);
    assert_eq!(scene.sound_paths_out_of_date(), None);
}
