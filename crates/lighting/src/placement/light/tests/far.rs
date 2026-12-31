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
fn plane(across: f32, collider: bool) -> Solid {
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
fn a_9_km_plane_under_a_track_costs_few_probes() {
    let mut solids = track();
    solids.push(plane(9000.0, false));
    // A cell coarser than a bake grows to over it, for the time of a test.
    let probes = plan(&coarse(&solids, 3.5), &manual());
    assert!(probes.len() < 20_000, "{}", probes.len());
    // The plain still has some, to its far corners.
    let corner = |p: &Vec3| p.x.abs() > 2000.0 && p.z.abs() > 2000.0;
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

#[test]
fn a_collider_as_wide_as_the_plain_says_nothing_of_where_actors_are() {
    assert_eq!(actors(&[plane(9000.0, true)]), []);
    assert_eq!(actors(&[plane(9000.0, false)]), []);
    assert_eq!(actors(&[plane(250.0, true)]).len(), 1);
    // A ring of road 1 km across covers little of its box.
    let road: Vec<Solid> = (0..4)
        .map(|i| {
            let mut s = Solid::cuboid(
                Vec3::new(-500.0, -0.2, -505.0),
                Vec3::new(500.0, 0.0, -495.0),
            );
            let turn = glam::Quat::from_rotation_y(i as f32 * std::f32::consts::FRAC_PI_2);
            s.vertices.iter_mut().for_each(|v| *v = turn * *v);
            s
        })
        .collect();
    assert_eq!(actors(&road).len(), 4);
}

/// A walked 300 m ground.
fn walked(actor: bool) -> usize {
    let mut scene = Scene::new();
    add(&mut scene, [-150.0, -1.0, -150.0], [150.0, 0.0, 150.0]);
    add(&mut scene, [-20.0, 0.0, 5.0], [20.0, 1.0, 5.3]);
    if actor {
        let id = scene.add_entity("Player".to_string());
        scene
            .world
            .set_character_controller(id, Some(Default::default()));
    }
    let mut floor = survey(&scene, None, 0.5).expect("a floor");
    floor.walked = true;
    plan_light_probes(&scene, &layout(&scene), Some(&floor), SPACING, &[]).len()
}

#[test]
fn a_navmesh_over_a_wide_ground_counts_only_with_an_actor_to_walk_it() {
    let (empty, peopled) = (walked(false), walked(true));
    assert!(empty * 3 < peopled, "{empty} {peopled}");
}
