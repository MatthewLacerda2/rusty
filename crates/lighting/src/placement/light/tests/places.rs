//! Where no probe may stand, and what a plan depends on.

use super::*;
use crate::placement::test_sites::{roofed_house, yard};

#[test]
fn no_probe_stands_in_a_solid_or_by_its_face_or_under_the_ground() {
    let mut scene = yard();
    roofed_house(&mut scene);
    // An alley 1.1 m wide, a cube's middle in one of its walls.
    add(&mut scene, [9.4, 0.0, -6.0], [10.4, 3.0, 6.0]);
    add(&mut scene, [11.5, 0.0, -6.0], [12.5, 3.0, 6.0]);
    // So the grid reaches far under the ground.
    add(&mut scene, [14.0, -12.0, 14.0], [15.0, 0.0, 15.0]);
    let layout = Layout::of(&boxes(&scene));
    let floor = survey(&scene, None, 0.5);
    let probes = plan_light_probes(&scene, &layout, floor.as_ref(), SPACING, &[]);
    let placed = Placed { layout, probes };
    assert!(placed.within([-5.0, 0.0, -5.0], [5.0, 4.0, 5.0]) > 0);
    let alley = placed.within([10.4, 0.0, -6.0], [11.5, 2.0, 6.0]);
    assert!(alley >= 5, "finest, for an actor fits: {alley}");
    for &p in &placed.probes {
        assert!(p.y > 0.0, "under the ground: {p}");
        for (lo, hi) in boxes(&scene).iter().filter_map(|b| b.bounds()) {
            let off = p.distance(p.clamp(lo, hi));
            assert!(off >= PROBE_CLEARANCE, "{off} m off {lo}..{hi}: {p}");
        }
    }
}

#[test]
fn a_sealed_hollow_no_actor_stands_in_has_none() {
    let mut scene = yard();
    // A closed room of thin walls on the ground.
    for (lo, hi) in [
        ([-5.0, 0.0, 4.8], [5.0, 3.0, 5.0]),
        ([-5.0, 0.0, -5.0], [5.0, 3.0, -4.8]),
        ([-5.0, 0.0, -4.8], [-4.8, 3.0, 4.8]),
        ([4.8, 0.0, -4.8], [5.0, 3.0, 4.8]),
        ([-5.0, 3.0, -5.0], [5.0, 3.2, 5.0]),
    ] {
        add(&mut scene, lo, hi);
    }
    let layout = layout(&scene);
    let within = |p: &&Vec3| p.x.abs() < 5.0 && p.z.abs() < 5.0 && p.y < 3.2;
    for (within_too, walked, some) in [
        (true, true, true),
        (false, true, false),
        // Nothing says that no actor gets in.
        (false, false, true),
    ] {
        let mut floor = survey(&scene, None, 0.5).expect("a floor");
        floor.walked = walked;
        let grid = &mut floor.grid;
        for i in 0..grid.cells.len() {
            let at = grid.centre(i % grid.width, i / grid.width);
            if !within_too && at.abs().max_element() < 6.0 {
                grid.cells[i] = None;
            }
        }
        let probes = plan_light_probes(&scene, &layout, Some(&floor), SPACING, &[]);
        assert!(probes.iter().any(|p| !within(&p)));
        assert_eq!(probes.iter().any(|p| within(&p)), some);
    }
}

#[test]
fn a_room_two_doorways_from_any_actor_is_lit() {
    let mut scene = Scene::new();
    hall(&mut scene, [25.0, 4.0, 8.0], 0.5);
    for x in [8.0, 16.5] {
        add(&mut scene, [x, 0.0, 0.0], [x + 0.5, 4.0, 3.0]);
        add(&mut scene, [x, 0.0, 5.0], [x + 0.5, 4.0, 8.0]);
    }
    let layout = layout(&scene);
    let spaces = layout.spaces.as_ref().expect("three rooms");
    let far = spaces.at(Vec3::new(21.0, 2.0, 4.0)).expect("the far room");
    let near = spaces.at(Vec3::ONE).expect("the near room");
    let stood = [(IVec3::ZERO, near)].into_iter().collect();
    assert!(lit(spaces, Some(&stood))[far]);
}

#[test]
fn a_manual_probe_keeps_its_place_on_its_own_side_of_a_wall() {
    let mut scene = Scene::new();
    hall(&mut scene, [16.0, 4.0, 8.0], 0.5);
    add(&mut scene, [8.9, 0.0, 0.0], [9.1, 4.0, 8.0]);
    let bare = place(&scene).probes;
    let beside = |p: &&Vec3| p.x > 9.1 && p.x < 10.5;
    let own = *bare.iter().find(beside).expect("by the wall");
    let manual = own + Vec3::splat(0.1);
    let placed = place_by(&scene, &[manual, Vec3::NAN]).probes;
    let gone: Vec<Vec3> = bare
        .iter()
        .filter(|p| !placed.contains(p))
        .copied()
        .collect();
    assert_eq!(gone, [own]);
    assert!(!placed.contains(&manual), "it is the scene's already");
    let mirrored = own.with_x(8.5);
    let across = place_by(&scene, &[mirrored]).probes;
    assert!(across.contains(&own), "the wall stands between");
}

#[test]
fn a_level_places_the_same_twice_and_nothing_of_nothing() {
    let mut scene = yard();
    roofed_house(&mut scene);
    let bits = |s: &Scene| -> Vec<[u32; 3]> {
        let probes = place(s).probes;
        probes
            .iter()
            .map(|p| p.to_array().map(f32::to_bits))
            .collect()
    };
    assert_eq!(bits(&scene), bits(&scene));
    assert_eq!(bits(&Scene::new()), Vec::<[u32; 3]>::new());
}

#[test]
fn a_broken_spacing_is_held_to_what_places_some() {
    let mut scene = Scene::new();
    hall(&mut scene, [6.0, 4.0, 6.0], 0.5);
    let layout = layout(&scene);
    let of = |spacing: f32| plan_light_probes(&scene, &layout, None, spacing, &[]);
    assert!(!of(1.0).is_empty());
    assert_eq!(of(0.001), of(1.0));
    assert_eq!(of(f32::NAN), of(1.0));
    assert!(!of(16.0).is_empty());
    assert_eq!(of(f32::INFINITY), of(16.0));
}

#[test]
fn a_wide_spacing_still_places_by_where_actors_stand() {
    let mut scene = Scene::new();
    // No middle of a 5 m cube is within an actor's height of it.
    add(&mut scene, [-20.0, 0.0, -20.0], [20.0, 3.0, 20.0]);
    let floor = survey(&scene, None, 0.5);
    let layout = layout(&scene);
    let count = |floor| plan_light_probes(&scene, &layout, floor, 10.0, &[]).len();
    assert!(count(floor.as_ref()) > count(None));
}
