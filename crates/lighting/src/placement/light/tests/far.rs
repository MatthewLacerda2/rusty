//! Open air far from where actors are: it costs a handful of probes, not a grid.

use super::*;

/// Ground and two barriers.
fn track() -> Vec<Solid> {
    let part = |lo: [f32; 3], hi: [f32; 3]| Solid::cuboid(Vec3::from(lo), Vec3::from(hi));
    vec![
        part([-20.0, -0.2, -5.0], [20.0, 0.0, 5.0]),
        part([-20.0, 0.0, -5.3], [20.0, 1.0, -5.0]),
        part([-20.0, 0.0, 5.0], [20.0, 1.0, 5.3]),
    ]
}

/// A square render mesh under it all, `across` metres, or with a collider.
pub(super) fn plane(across: f32, collider: bool) -> Solid {
    let r = across * 0.5;
    let corner = |x: f32, z: f32| Vec3::new(x * r, -0.25, z * r);
    Solid {
        vertices: vec![
            corner(-1.0, -1.0),
            corner(1.0, -1.0),
            corner(1.0, 1.0),
            corner(-1.0, 1.0),
        ],
        triangles: vec![[0, 2, 1], [0, 3, 2]],
        convex: false,
        collider,
    }
}

fn manual() -> Vec<Vec3> {
    (-5..=5)
        .map(|i| Vec3::new(i as f32 * 4.0, 1.5, 0.0))
        .collect()
}

fn plan(layout: &Layout, manual: &[Vec3]) -> Vec<Vec3> {
    let scene = Scene::new();
    plan_light_probes(&scene, layout, None, SPACING, manual)
}

fn coarse(solids: &[Solid], cell: f32) -> Layout {
    Layout {
        spaces: Spaces::find(solids, cell),
        rays: Rays::build(triangles(solids)),
        actors: actors(solids),
    }
}

/// By the track, where the probes are to be as they were with none thinned.
fn by_track(probes: &[Vec3]) -> Vec<[u32; 3]> {
    let by = |p: &&Vec3| p.x.abs() < 28.0 && p.z.abs() < 13.0;
    let bits = |p: &Vec3| p.to_array().map(f32::to_bits);
    probes.iter().filter(by).map(bits).collect()
}

#[test]
fn a_plain_far_wider_than_the_track_costs_few_probes() {
    let mut solids = track();
    solids.push(plane(2000.0, false));
    // Coarser than a bake's grid, for the time of a test. Unthinned: tens of thousands.
    let probes = plan(&coarse(&solids, 3.5), &manual());
    assert!(probes.len() < 3_000, "{}", probes.len());
    // The plain still has some, to its far corners.
    let corner = |p: &Vec3| p.x.abs() > 500.0 && p.z.abs() > 500.0;
    assert!(probes.iter().any(corner));
    assert!(!by_track(&probes).is_empty());
}

#[test]
fn the_tracks_own_probes_are_as_before() {
    let mut solids = track();
    solids.push(plane(300.0, false));
    let whole = Layout {
        actors: Vec::new(),
        ..coarse(&solids, 0.5)
    };
    let before = plan(&whole, &[]);
    let after = plan(&coarse(&solids, 0.5), &[]);
    assert!(after.len() * 2 < before.len(), "{}", after.len());
    assert_eq!(by_track(&after), by_track(&before));
}

#[test]
fn manual_probes_alone_say_where_actors_are() {
    let solids = [plane(300.0, false)];
    let layout = coarse(&solids, 0.5);
    let whole = plan(&layout, &[]);
    let thinned = plan(&layout, &manual());
    assert!(thinned.len() * 2 < whole.len(), "{}", thinned.len());
    let by = |p: &&Vec3| p.x.abs() < 36.0 && p.z.abs() < 20.0;
    assert!(thinned.iter().filter(by).count() > 0);
}
