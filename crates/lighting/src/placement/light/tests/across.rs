//! The far side of a thin wall never has the nearer probe.

use super::*;

/// A wall at `x`, what stands by it, and where along it.
fn either_side_has_a_probe_as_near(x: f32, by: &[([f32; 3], [f32; 3])], along: &[f32]) {
    let mut scene = Scene::new();
    add(&mut scene, [-7.0, -0.5, -4.0], [7.0, 0.0, 4.0]);
    add(&mut scene, [x - 0.1, 0.0, -2.0], [x + 0.1, 4.0, 2.0]);
    for (lo, hi) in by {
        add(
            &mut scene,
            [x + lo[0], lo[1], lo[2]],
            [x + hi[0], hi[1], hi[2]],
        );
    }
    let placed = place(&scene);
    for (side, &z) in [-0.11, 0.11]
        .iter()
        .flat_map(|s| along.iter().map(move |z| (s, z)))
    {
        let at = Vec3::new(x + side, 1.0, z);
        let past = placed.probes.iter().filter(|&&p| !placed.sees(at, p));
        let past = past.map(|p| p.distance(at)).fold(f32::MAX, f32::min);
        let own = placed.nearest(at);
        assert!(
            own <= past + 0.02,
            "{own} m to {past} past it, at {at}, by {by:?}"
        );
    }
}

/// Across a cube of the finest.
fn places() -> impl Iterator<Item = f32> {
    (0..5).map(|k| k as f32 * 0.4)
}

#[test]
fn a_thin_wall_wherever_it_stands_has_a_probe_as_near_on_either_side() {
    places().for_each(|x| either_side_has_a_probe_as_near(x, &[], &[0.0, 0.9]));
}

#[test]
fn a_thing_by_a_thin_wall_hides_it_from_no_probe() {
    let left = ([-0.5, 0.0, -0.5], [-0.1, 0.5, 0.5]);
    let right = ([0.1, 0.0, -0.5], [0.5, 0.5, 0.5]);
    let bench = ([-0.9, 0.0, -2.0], [-0.1, 0.8, 2.0]);
    let post = ([-0.9, 0.0, -0.1], [-0.7, 3.0, 0.1]);
    for by in [&[left][..], &[right], &[left, right], &[bench], &[post]] {
        // Straight across from a row of probes.
        places().for_each(|x| either_side_has_a_probe_as_near(x, by, &[0.0]));
    }
}

#[test]
fn a_probe_across_a_bent_wall_keeps_off_it_too() {
    let mut scene = Scene::new();
    add(&mut scene, [-5.0, -0.5, -5.0], [5.0, 0.0, 5.0]);
    let floor = survey(&scene, None, 0.5);
    for k in 0..6 {
        // Eight thin sides, open on top.
        let middle = Vec3::new(k as f32 * 0.07, 0.0, k as f32 * 0.11);
        let corner = |i: u32, r: f32, y: f32| {
            let turn = i as f32 * std::f32::consts::FRAC_PI_4;
            middle + Vec3::new(turn.cos() * r, y, turn.sin() * r)
        };
        let mut solids = boxes(&scene);
        solids.extend((0..8).map(|i| {
            let mut side = Solid::cuboid(Vec3::ZERO, Vec3::ONE);
            side.vertices = (0..8)
                .map(|c| corner(i + (c & 1), [1.5, 1.55][c as usize >> 2], (c & 2) as f32))
                .collect();
            side
        }));
        let layout = Layout {
            spaces: Spaces::find(&solids, 0.25),
            rays: Rays::build(triangles(&solids)),
            actors: Vec::new(),
        };
        for spacing in [1.0, 1.5, 2.0] {
            let probes = plan_light_probes(&scene, &layout, floor.as_ref(), spacing, &[]);
            assert!(
                probes.iter().any(|p| p.distance(middle) < 1.2),
                "none inside"
            );
            for &p in &probes {
                let hit = layout.rays.nearest_within(p, PROBE_CLEARANCE, |_| true);
                assert!(hit.is_none(), "{hit:?} off {p}, {spacing} apart");
            }
        }
    }
}
