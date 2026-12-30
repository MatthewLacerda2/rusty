//! What a capture shadows when the lamps, the player's view or the preset change between its faces.

use super::*;
use CubemapFace::{NegX, PosX, PosY, PosZ};

/// 12 of the 16 tiles held in view: a point light more finds no room.
fn full() -> Vec<Lamp> {
    vec![by_player(1), point(2, Vec3::new(1.0, 0.0, -5.0))]
}

#[test]
fn a_lamp_the_player_does_not_hold_takes_the_smallest_tiles_of_free_room() {
    let mut rig = Rig::new();
    let lamps = [by_player(1), by_probe(2)];
    let player = rig.player(&lamps, Vec3::ZERO);
    assert_eq!(shadowed(&player, &lamps), [1], "control");
    let plan = rig.face(&lamps, PosX);
    assert_eq!((shadowed(&plan, &lamps), plan.dropped), (vec![2], 0));
    assert_eq!(plan.tiles.len(), 6);
    assert!(plan.tiles.iter().all(|t| t.size == MIN_TILE));
}

#[test]
fn a_lamp_the_player_holds_is_read_where_it_is_at_its_size() {
    let mut rig = Rig::new();
    let spot = light(LightType::Spotlight, Vec3::new(0.0, 0.0, 17.0), 1.0);
    let lamps = [(1, spot)];
    let player = rig.player(&lamps, Vec3::Z * 21.0);
    assert!(player.tiles[0].size > MIN_TILE, "control");
    assert_eq!(rig.face(&lamps, CubemapFace::NegZ).tiles, player.tiles);
    rig.player(&[(1, spot)], Vec3::Z * -40.0);
    let away = rig.face(&lamps, CubemapFace::NegZ).tiles;
    assert_eq!(away, player.tiles, "out of the player's view too");
}

#[test]
fn with_no_room_a_lamp_is_unshadowed_in_all_six_faces_even_once_there_is_some() {
    let mut rig = Rig::new();
    let mut lamps = full();
    lamps.push(by_probe(3));
    rig.player(&lamps, Vec3::ZERO);
    for (i, face) in CubemapFace::ALL.into_iter().enumerate() {
        if i == 3 {
            lamps.remove(0);
            rig.player(&lamps, Vec3::ZERO);
        }
        assert!(!rig.tore(&lamps));
        let plan = rig.face(&lamps, face);
        assert_eq!(plan.dropped, 1, "{face:?}");
        assert!(!shadowed(&plan, &lamps).contains(&3), "{face:?}");
    }
    rig.capture.begin(rig.quality, rig.size());
    let next = rig.face(&lamps, PosX);
    assert_eq!(shadowed(&next, &lamps), [3], "the next capture");
}

#[test]
fn room_goes_to_the_lamp_that_matters_most_to_the_probe_whichever_face_comes_first() {
    let mut rig = Rig::new();
    let far = point(2, PROBE - Vec3::X * 6.0);
    let near = point(3, PROBE + Vec3::X * 4.5);
    let lamps = [by_player(1), far, near];
    rig.player(&lamps, Vec3::ZERO);
    assert_eq!(rig.face(&lamps, NegX).dropped, 1, "room for one");
    assert_eq!(shadowed(&rig.face(&lamps, PosX), &lamps), [3]);
}

#[test]
fn a_capture_starts_over_when_the_player_takes_the_room_of_a_lamp_it_drew() {
    let mut rig = Rig::new();
    let lamp = by_probe(3);
    let mut lamps = vec![by_player(1), lamp];
    rig.player(&lamps, Vec3::ZERO);
    assert_eq!(shadowed(&rig.face(&lamps, PosX), &lamps), [3]);
    lamps = [full(), vec![lamp]].concat();
    let player = rig.player(&lamps, Vec3::ZERO);
    assert_eq!(player.shadows.len(), 2, "the player gets its room back");
    assert!(rig.tore(&lamps));
    assert!(rig.face(&lamps, PosX).tiles.is_empty(), "over, without it");
    rig.player(&[lamp], Vec3::ZERO);
    assert!(!rig.tore(&[lamp]), "once");
    assert!(rig.face(&[lamp], PosY).tiles.is_empty());
}

#[test]
fn a_lamp_no_face_has_shown_yet_loses_its_room_without_starting_over() {
    let mut rig = Rig::new();
    let lamp = point(3, PROBE + Vec3::X * 6.0);
    rig.player(&[by_player(1), lamp], Vec3::ZERO);
    assert_eq!(rig.face(&[by_player(1), lamp], NegX).tiles.len(), 0);
    let lamps = [full(), vec![lamp]].concat();
    rig.player(&lamps, Vec3::ZERO);
    assert!(!rig.tore(&lamps));
    assert_eq!(rig.face(&lamps, PosX).dropped, 1);
}

#[test]
fn a_lamp_switched_off_moved_or_removed_between_faces_keeps_or_frees_its_tiles() {
    let mut rig = Rig::new();
    let lamps = [by_probe(1), by_probe(2)];
    let origins = |plan: &AtlasPlan| plan.tiles.iter().map(|t| t.origin).collect::<Vec<_>>();
    let first = rig.face(&lamps, PosX);
    assert_eq!(first.shadows.len(), 2);

    let mut off = lamps;
    off[0].1.intensity = 0.0;
    assert_eq!(shadowed(&rig.face(&off, PosY), &off), [2]);
    let moved = [point(1, PROBE + Vec3::X * 0.5), lamps[1]];
    let plan = rig.face(&moved, PosZ);
    let sorted = |mut o: Vec<[u32; 2]>| {
        o.sort();
        o
    };
    assert_eq!(sorted(origins(&plan)), sorted(origins(&first)));
    assert_ne!(plan.tiles, first.tiles, "drawn from where it is now");

    assert!(!rig.tore(&lamps[1..]), "a removed lamp tears nothing");
    let other = [lamps[1], by_probe(3)];
    let plan = rig.face(&other, PosX);
    assert_eq!(shadowed(&plan, &other), [2, 3], "its room serves another");
}

#[test]
fn another_preset_between_faces_starts_the_capture_over_in_the_new_atlas() {
    let mut rig = Rig::new();
    let lamps = [by_probe(1), by_probe(2), by_probe(3)];
    assert_eq!(rig.face(&lamps, PosX).dropped, 1);
    rig.quality.lamp_atlas_resolution = LampAtlas::Side(1024);
    assert!(rig.tore(&lamps) && !rig.tore(&lamps));
    assert_eq!(rig.face(&lamps, PosX).dropped, 0);
    rig.quality.lamp_atlas_resolution = LampAtlas::Side(512);
    assert!(rig.tore(&lamps));
    let plan = rig.face(&lamps, PosX);
    assert!(plan.tiles.iter().flat_map(|t| t.origin).all(|o| o < 512));
    rig.quality.active = false;
    assert!(rig.tore(&lamps), "shadows off");
}

#[test]
fn a_second_capture_in_the_frame_has_the_firsts_room() {
    let mut rig = Rig::new();
    let lamps = [by_player(1), by_probe(2)];
    rig.player(&lamps, Vec3::ZERO);
    assert_eq!(rig.face(&lamps, PosX).tiles.len(), 6);
    rig.capture.begin(rig.quality, rig.size());
    let mut brighter = by_probe(3);
    brighter.1.intensity = 2.0;
    let lamps = [by_player(1), by_probe(2), brighter];
    assert_eq!(shadowed(&rig.face(&lamps, PosX), &lamps), [3]);
}
