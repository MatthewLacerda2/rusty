//! Open ground, which a box would bury to its peak.

use super::*;

/// How far `g` stands off `height` at worst, on a grid over `side` metres.
fn off(g: &Geometry, side: f32, height: impl Fn(f32, f32) -> f32) -> f32 {
    let at = |i: u32| (i as f32 + 0.5) / 8.0 * side;
    let places = (0..64).map(|i| (at(i % 8), at(i / 8)));
    places
        .map(|(x, z)| (height_at(g, x, z) - height(x, z)).abs())
        .fold(0.0, f32::max)
}

#[test]
fn a_hill_alone_on_a_box_s_budget_stays_a_hill() {
    let mut piece = read(&street(1));
    piece.meshes.truncate(1);
    let hill = |x: f32, z: f32| 40.0 * (x * 0.0491).sin() * (z * 0.0491).sin();
    lay(&mut piece.meshes[0], 16, 4.0, hill);
    let g = geometry(&piece, &StandInSettings::default()).expect("a stand-in");
    assert!(triangles(&g) <= 12, "{}", triangles(&g));
    let worst = off(&g, 64.0, hill);
    assert!(worst < 14.0, "{worst} m off a 40 m hill");
}

/// Its many slopes together cover more than its bounds do, so seen from the side it is full.
#[test]
fn ridges_among_towers_do_not_bury_them() {
    let mut piece = read(&street(60));
    let ridges = |x: f32, z: f32| 4.0 * (x * 0.6).sin() * (z * 0.6).cos();
    lay(&mut piece.meshes[0], 24, 300.0 / 24.0, ridges);
    let settings = StandInSettings::default();
    let count: usize = piece.meshes.iter().map(|m| m.indices.len() / 3).sum();
    let g = geometry(&piece, &settings).expect("a stand-in");
    assert!(triangles(&g) <= settings.budget(count));
    let open = [(50.0, 150.0), (150.0, 100.0), (250.0, 250.0), (20.0, 280.0)];
    let heights = open.map(|(x, z)| height_at(&g, x, z));
    let filled = heights.iter().filter(|&&h| h > 3.9).count();
    assert_eq!(filled, 0, "{heights:?}");
    assert!(height_at(&g, 101.0, 5.0) > 9.0, "no tower");
}

/// The merge itself thins ground, where its neighbours leave no room for its share.
#[test]
fn ground_gives_up_triangles_before_it_is_boxed() {
    let mut piece = read(&street(1));
    piece.meshes.truncate(2);
    let hill = |x: f32, z: f32| 6.0 * (x * 0.0785).sin() * (z * 0.0785).sin();
    lay(&mut piece.meshes[0], 12, 40.0 / 12.0, hill);
    let settings = StandInSettings {
        triangle_share: 0.07,
        ..Default::default()
    };
    assert_eq!(settings.budget(300), 21);
    let g = geometry(&piece, &settings).expect("a stand-in");
    assert!(triangles(&g) <= 21);
    assert!(height_at(&g, 35.0, 35.0) < 5.0, "a slab");
    assert!(height_at(&g, 2.5, 6.0) > 9.0, "no tower");
}

/// Places of 100 on ridged ground at its peaks' height.
fn buried_by(rocks: u32) -> usize {
    let mut piece = read(&street(rocks / 3));
    let ridges = |x: f32, z: f32| 4.0 * (x * 0.6).sin() * (z * 0.6).cos();
    lay(&mut piece.meshes[0], 24, 300.0 / 24.0, ridges);
    for (i, rock) in piece.meshes.iter_mut().enumerate().skip(1) {
        let corners = rock.positions.iter().copied();
        let low = corners.fold(Vec3::INFINITY, Vec3::min);
        let z = (i * 91 + i / 299 * 41) % 299;
        let at = Vec3::new((i * 37 % 299) as f32, -1.0, z as f32);
        let small = |p: &mut Vec3| *p = (*p - low).min(Vec3::ONE) + at;
        rock.positions.iter_mut().for_each(small);
    }
    assert_eq!(piece.meshes.len(), rocks as usize + 1);
    let g = geometry(&piece, &StandInSettings::default()).expect("a stand-in");
    let places = (0..100).map(|i| ((i % 10) as f32 * 29.0 + 7.0, (i / 10) as f32 * 29.0 + 7.0));
    places.filter(|p| height_at(&g, p.0, p.1) > 3.9).count()
}

/// Rocks among the ridges cost nothing to box with them, going by bounds alone.
#[test]
fn rocks_do_not_take_the_ground_into_their_box() {
    let buried = buried_by(360);
    assert!(buried <= 5, "{buried} of 100 places");
}

#[test]
fn a_crowd_of_rocks_does_not_take_the_ground_either() {
    let buried = buried_by(2400);
    assert!(buried <= 5, "{buried} of 100 places");
}

fn part(mesh: &BakeMesh) -> (Vec<[f32; 3]>, parts::Part) {
    let positions: Vec<[f32; 3]> = mesh.positions.iter().map(|p| p.to_array()).collect();
    let part = parts::Part::of_mesh(&positions, mesh.indices.clone());
    (positions, part)
}

#[test]
fn ground_with_fewer_triangles_keeps_its_outline_and_its_height() {
    let mut mesh = read(&street(1)).meshes.remove(0);
    let bowl = |x: f32, z: f32| ((x - 8.0).powi(2) + (z - 8.0).powi(2)) * 0.05;
    lay(&mut mesh, 16, 1.0, bowl);
    let (positions, whole) = part(&mesh);
    let made = surface::fewer(&positions, &whole, 2).expect("ground");
    assert!((3..100).contains(&made.triangles()), "{}", made.triangles());
    let (was, now) = (whole.surface.expect("open"), made.surface.expect("open"));
    assert!(now.stands_for(&was));
}

#[test]
fn ground_is_brought_down_to_a_share_under_a_box_s() {
    let mut mesh = read(&street(1)).meshes.remove(0);
    let hill = |x: f32, z: f32| 40.0 * (x * 0.0491).sin() * (z * 0.0491).sin();
    lay(&mut mesh, 16, 4.0, hill);
    let positions: Vec<[f32; 3]> = mesh.positions.iter().map(|p| p.to_array()).collect();
    let made = parts::of(&positions, &mesh.indices, 8);
    assert!((3..=16).contains(&made[0].triangles()));
}

/// A missing floor leaves a building open too, but a box is what it looks like.
#[test]
fn a_building_without_a_floor_is_no_ground() {
    let walls = |heights: &[f32]| {
        let mut mesh = read(&street(1)).meshes.remove(1);
        let unit = mesh.clone();
        (mesh.positions, mesh.indices) = (Vec::new(), Vec::new());
        for (i, &height) in heights.iter().enumerate() {
            let first = mesh.positions.len() as u32;
            let place = |p: &Vec3| Vec3::new(p.x + i as f32 * 5.0, p.y / 10.0 * height, p.z);
            mesh.positions.extend(unit.positions.iter().map(place));
            for t in unit.indices.chunks_exact(3) {
                if t.iter().any(|&i| unit.positions[i as usize].y > 0.0) {
                    mesh.indices.extend(t.iter().map(|i| first + i));
                }
            }
        }
        part(&mesh).1
    };
    assert!(!walls(&[2.0, 2.1]).ground, "a low shop");
    assert!(!walls(&[60.0, 20.0]).ground, "a tower and its wing");
}
