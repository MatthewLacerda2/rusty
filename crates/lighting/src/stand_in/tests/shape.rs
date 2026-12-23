//! What the stand-in keeps of the piece it is drawn for.

use glam::Quat;

use rusty_scene::create::{create_entity, Primitive};

use super::*;

#[test]
fn a_street_lands_in_its_budget_with_its_bounds_and_its_gap() {
    let g = made(&street(40)).expect("a stand-in");
    let budget = StandInSettings::default().budget(121 * 12);
    assert_eq!(budget, 29);
    assert!((12..=budget).contains(&triangles(&g)), "{}", triangles(&g));
    assert_eq!(
        bounds(&g),
        (Vec3::new(0.0, -0.1, 0.0), Vec3::new(200.0, 14.0, 40.0))
    );
}

#[test]
fn a_larger_budget_keeps_the_street_between_two_rows() {
    let settings = StandInSettings {
        triangle_share: 0.05,
        ..Default::default()
    };
    let g = geometry(&read(&street(40)), &settings).expect("a stand-in");
    assert!(triangles(&g) <= settings.budget(121 * 12));
    let [near, street, far] = [5.0, 20.0, 33.0].map(|z| height_at(&g, 101.0, z));
    assert!(near >= 10.0 && far >= 10.0, "a row is missing");
    assert!(street < 0.1, "the street is filled in");
}

#[test]
fn a_piece_of_one_box_keeps_the_box() {
    let mut scene = Scene::new();
    let id = block(
        &mut scene,
        "Box",
        Vec3::new(3.0, 0.0, -2.0),
        Vec3::new(5.0, 7.0, 1.0),
    );
    scene.world.transform_mut(id).expect("made").rotation = Quat::from_rotation_y(0.5);
    let g = made(&scene).expect("a stand-in");
    assert_eq!(triangles(&g), 12);
    let world = scene.world.local_to_world(id);
    let back = world.inverse();
    for v in &g.vertices {
        let local = back.transform_point3(v.position);
        assert!((local.abs() - 0.5).abs().max_element() < 1e-4, "{local}");
        let out = back.transform_vector3(v.normal) * Vec3::new(2.0, 7.0, 3.0);
        assert!(out.dot(local) > 0.0, "a normal looks in");
    }
}

/// A smooth hill is one part: boxed, it would be a slab over the whole piece.
#[test]
fn a_dense_surface_is_simplified_not_boxed() {
    let mut scene = Scene::new();
    let id = create_entity(&mut scene, "Dome", Some(Primitive::Sphere));
    scene.world.set_static(id, true);
    scene.world.transform_mut(id).expect("made").scale = Vec3::splat(20.0);
    let piece = read(&scene);
    let full = piece.meshes[0].indices.len() / 3;
    let settings = StandInSettings {
        triangle_share: 0.2,
        ..Default::default()
    };
    let g = geometry(&piece, &settings).expect("a stand-in");
    assert!(triangles(&g) <= settings.budget(full) && triangles(&g) > 12);
    let far = g.vertices.iter().map(|v| v.position.length());
    assert!(
        far.fold(0.0, f32::max) < 10.01,
        "a corner stands off the sphere"
    );
}

/// One mesh of boxes that share corners, which a simplifier turns into spikes.
#[test]
fn a_connected_row_of_boxes_keeps_its_walls() {
    let mut row = read(&street(24));
    let mut one = row.meshes[0].clone();
    (one.positions, one.indices) = (Vec::new(), Vec::new());
    for tower in row
        .meshes
        .iter()
        .filter(|m| m.positions.iter().all(|p| p.y >= 0.0 && p.z <= 12.0))
    {
        let first = one.positions.len() as u32;
        one.positions.extend(&tower.positions);
        one.indices.extend(tower.indices.iter().map(|i| first + i));
    }
    row.meshes = vec![one];
    let settings = StandInSettings {
        triangle_share: 0.1,
        ..Default::default()
    };
    let g = geometry(&row, &settings).expect("a stand-in");
    assert!(triangles(&g) <= settings.budget(24 * 12));
    for x in [1.0, 41.0, 81.0, 119.0] {
        for z in [1.0, 11.0] {
            let height = height_at(&g, x, z);
            assert!((9.0..=14.0).contains(&height), "{height} m at {x}, {z}");
        }
    }
}

/// Ground is never boxed with what stands on it: a slab would bury the towers.
#[test]
fn towers_stand_on_a_hill_that_stays_a_hill() {
    let mut piece = read(&street(8));
    let ground = &mut piece.meshes[0];
    let hill = |x: f32, z: f32| 6.0 * (x * 0.08).sin() * (z * 0.08).sin();
    let at = |x: u32, z: u32| (x as f32, z as f32);
    let corners = (0..=40).flat_map(|z| (0..=40).map(move |x| at(x, z)));
    ground.positions = corners.map(|(x, z)| Vec3::new(x, hill(x, z), z)).collect();
    let quad = |(x, z): (u32, u32)| {
        let a = z * 41 + x;
        [a, a + 41, a + 1, a + 1, a + 41, a + 42]
    };
    let cells = (0..40).flat_map(|z| (0..40).map(move |x| (x, z)));
    ground.indices = cells.flat_map(quad).collect();
    let g = geometry(&piece, &StandInSettings::default()).expect("a stand-in");
    assert!(triangles(&g) <= StandInSettings::default().budget(3200 + 24 * 12));
    for (x, z) in [(20.0, 20.0), (39.0, 20.0), (2.0, 24.0)] {
        let off = (height_at(&g, x, z) - hill(x, z)).abs();
        assert!(off < 2.0, "{off} m off the hill at {x}, {z}");
    }
    assert!(height_at(&g, 20.0, 5.0) > 9.0, "no tower");
}
