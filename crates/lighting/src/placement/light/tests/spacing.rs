//! The spacings a game may ask for, from the least to the most.

use super::*;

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
    // No middle of a cube is within an actor's height of these floors.
    for (floor, ceiling, spacing) in [
        (3.0, None, 10.0),
        // Most of him in the cube under a middle he is not at.
        (8.0, None, 10.0),
        (2.1, Some(3.9), 8.0),
    ] {
        let mut scene = Scene::new();
        add(&mut scene, [-14.0, floor - 1.0, -14.0], [14.0, floor, 14.0]);
        if let Some(y) = ceiling {
            add(&mut scene, [-14.0, y, -14.0], [14.0, y + 0.5, 14.0]);
        }
        let layout = layout(&scene);
        let spaces = layout.spaces.as_ref().expect("air");
        let lattice = Lattice::of(spacing * 0.5);
        let stood = survey(&scene, None, 0.5).map(|f| stood_in(&f.grid, spaces, lattice));
        let head = ceiling.unwrap_or(floor + 3.0);
        let own = (floor.midpoint(head) / lattice.fine).floor() as i32;
        let stood = stood.expect("a floor");
        assert!(!stood.is_empty());
        assert!(stood.iter().all(|(at, _)| at.y == own), "{floor}");
    }
}

#[test]
fn a_fine_spacing_keeps_off_surfaces_too() {
    let mut scene = Scene::new();
    hall(&mut scene, [5.0, 3.0, 5.0], 0.5);
    let layout = Layout::of(&boxes(&scene));
    for spacing in [1.0, 1.5] {
        let floor = survey(&scene, None, 0.5);
        let probes = plan_light_probes(&scene, &layout, floor.as_ref(), spacing, &[]);
        assert!(!probes.is_empty());
        for (lo, hi) in boxes(&scene).iter().filter_map(|b| b.bounds()) {
            let off = |p: &Vec3| p.distance(p.clamp(lo, hi));
            let near = probes.iter().find(|p| off(p) < PROBE_CLEARANCE);
            assert_eq!(near, None, "at {spacing}");
        }
    }
}
