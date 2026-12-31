//! The room a capture leaves for the next one, of any probe.

use super::*;
use CubemapFace::{NegX, PosX};

impl Rig {
    /// Another capture's first face.
    fn next(&mut self, lamps: &[Lamp]) -> AtlasPlan {
        self.capture.begin(self.quality, self.size());
        self.face(lamps, PosX)
    }
}

/// Where each of `lamps` has its tiles, `None` unshadowed.
fn places(plan: &AtlasPlan, lamps: &[Lamp]) -> Vec<Option<[u32; 2]>> {
    let first = |i: usize| plan.shadows.iter().find(|s| s.0 == i);
    let origin = |s: &(usize, u32)| plan.tiles[s.1 as usize].origin;
    (0..lamps.len()).map(|i| first(i).map(origin)).collect()
}

/// `lamps`, all but those of `ids` switched off.
fn only(lamps: &[Lamp], ids: &[u32]) -> Vec<Lamp> {
    let mut lamps = lamps.to_vec();
    for (_, l) in lamps.iter_mut().filter(|(id, _)| !ids.contains(id)) {
        l.intensity = 0.0;
    }
    lamps
}

#[test]
fn a_probe_that_ranks_the_lamps_the_other_way_finds_them_where_they_were() {
    let mut rig = Rig::new();
    let lamps = [-3.0, 3.0].map(|x| {
        (
            x as i32 as u32,
            light(LightType::Point, PROBE + Vec3::X * x, 1.0),
        )
    });
    rig.probe = PROBE - Vec3::X * 5.0;
    let first = rig.next(&lamps);
    rig.probe = PROBE + Vec3::X * 5.0;
    rig.capture.begin(rig.quality, rig.size());
    let second = rig.face(&lamps, NegX);
    assert_eq!(first.shadows.len(), 2, "control");
    assert_ne!(first.shadows[0].0, second.shadows[0].0, "control");
    assert_eq!(places(&first, &lamps), places(&second, &lamps));
}

#[test]
fn the_room_longest_unasked_for_goes_first_when_another_lamp_needs_some() {
    let mut rig = Rig::new();
    let all = [1, 2, 3].map(by_probe);
    // Lamp 1's room is the older, though its id is lower and it was placed first.
    let old = places(&rig.next(&only(&all, &[1, 2])), &all);
    rig.next(&only(&all, &[1]));
    let new = places(&rig.next(&only(&all, &[3])), &all);
    assert_eq!(new[2], old[1], "lamp 2's went");
    let back = places(&rig.next(&only(&all, &[1])), &all);
    assert_eq!(back[0], old[0], "lamp 1's stayed");
}

#[test]
fn a_new_lamp_takes_no_room_of_one_the_capture_shadows_after_it() {
    let mut rig = Rig::new();
    let mut all = [1, 2, 3].map(by_probe);
    let was = places(&rig.next(&only(&all, &[1, 2])), &all);
    all[2].1.intensity = 2.0;
    // Both rooms are as old: only that 2 is off says whose goes.
    let lamps = only(&all, &[1, 3]);
    let now = places(&rig.next(&lamps), &lamps);
    assert_eq!(now, [was[0], None, was[1]]);
}

#[test]
fn kept_room_never_decides_who_is_shadowed() {
    let mut rig = Rig::new();
    let mut all = [1, 2, 3].map(by_probe);
    rig.next(&only(&all, &[1, 2]));
    all[2].1.intensity = 2.0;
    let plan = rig.next(&all);
    assert_eq!(shadowed(&plan, &all), [1, 3], "as from nothing");
    let mut fresh = Rig::new();
    assert_eq!(shadowed(&fresh.next(&all), &all), [1, 3]);
}

#[test]
fn a_lamp_of_another_type_since_gives_its_room_back_for_one_that_fits() {
    let mut rig = Rig::new();
    let spot = |id, at| (id, light(LightType::Spotlight, at, 1.0));
    let mut lamps = vec![spot(1, PROBE), by_probe(2), spot(3, Vec3::Z * -8.0)];
    let player = rig.player(&lamps, Vec3::ZERO);
    assert_eq!(player.texels(), 4 * u64::from(MIN_TILE).pow(2), "control");
    assert_eq!(shadowed(&rig.next(&lamps[..2]), &lamps), [1, 2], "control");
    // 4 + 6 + 6 of 16 cells: only with the spot's old one.
    lamps[0] = by_probe(1);
    let plan = rig.next(&lamps[..2]);
    assert_eq!(shadowed(&plan, &lamps), [1, 2]);
    let mut origins: Vec<_> = plan.tiles.iter().map(|t| t.origin).collect();
    origins.sort();
    origins.dedup();
    assert_eq!(origins.len(), 12, "none twice");
}

#[test]
fn a_smaller_atlas_between_captures_leaves_no_room_of_the_old_one() {
    let mut rig = Rig::new();
    let lamps = [by_probe(1), by_probe(2)];
    rig.quality.lamp_atlas_resolution = LampAtlas::Side(1024);
    let old = rig.next(&lamps);
    assert!(old.tiles.iter().any(|t| t.origin[1] >= 512), "control");
    rig.quality.lamp_atlas_resolution = LampAtlas::Side(512);
    let plan = rig.next(&lamps);
    assert_eq!(plan.shadows.len(), 2);
    assert!(plan.tiles.iter().flat_map(|t| t.origin).all(|o| o < 512));
}
