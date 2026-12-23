//! More parts than the merge pairs up at once, and parts that crowd around one.

use super::merge::LOOKS;
use super::*;

/// `mesh` with a corner at `at`, stretched to `size`.
fn put(piece: &mut BakeScene, mesh: &BakeMesh, at: Vec3, size: Vec3) {
    let mut mesh = mesh.clone();
    mesh.positions.iter_mut().for_each(|p| *p = *p * size + at);
    piece.meshes.push(mesh);
}

fn unit_box() -> BakeMesh {
    let mut unit = Scene::new();
    block(&mut unit, "Box", Vec3::ZERO, Vec3::ONE);
    read(&unit).meshes.remove(0)
}

fn stand_in(piece: &BakeScene) -> Geometry {
    let count: usize = piece.meshes.iter().map(|m| m.indices.len() / 3).sum();
    let settings = StandInSettings::default();
    let g = geometry(piece, &settings).expect("a stand-in");
    assert!(triangles(&g) <= settings.budget(count));
    g
}

#[test]
fn a_crowded_piece_meets_its_budget_and_keeps_its_outermost_part() {
    let (mut piece, unit) = (BakeScene::default(), unit_box());
    for i in 0..2500 {
        let at = Vec3::new((i % 50) as f32, 0.0, (i / 50) as f32) * 3.0;
        put(&mut piece, &unit, at, Vec3::ONE);
    }
    put(
        &mut piece,
        &unit,
        Vec3::new(20.0, 90.0, 20.0),
        Vec3::splat(0.25),
    );
    let g = stand_in(&piece);
    assert_eq!(bounds(&g), (Vec3::ZERO, Vec3::new(148.0, 90.25, 148.0)));
}

#[test]
fn a_crowded_floor_has_no_hole() {
    let (mut piece, mut tile) = (BakeScene::default(), unit_box());
    lay(&mut tile, 1, 1.0, |_, _| 0.0);
    for i in 0..2500 {
        let at = Vec3::new((i % 50) as f32, 0.0, (i / 50) as f32);
        put(&mut piece, &tile, at, Vec3::ONE);
    }
    let g = stand_in(&piece);
    for i in 0..2500 {
        let (x, z) = ((i % 50) as f32 + 0.3, (i / 50) as f32 + 0.6);
        assert_eq!(height_at(&g, x, z), 0.0, "a hole at {x}, {z}");
    }
}

/// Each leaf is little to lose, a crown is not.
#[test]
fn a_wood_of_loose_leaves_keeps_every_crown() {
    let (mut piece, mut leaf) = (BakeScene::default(), unit_box());
    lay(&mut leaf, 1, 1.0, |x, z| (x + z) * 0.5);
    for i in 0..3600u32 {
        let (tree, leaf_at) = (i / 100, i % 100);
        let corner = Vec3::new((tree % 6) as f32 * 8.0, 4.0, (tree / 6) as f32 * 8.0);
        let spread = Vec3::new(
            (leaf_at % 5) as f32,
            (leaf_at / 25) as f32,
            (leaf_at / 5 % 5) as f32,
        );
        put(&mut piece, &leaf, corner + spread * 0.8, Vec3::splat(0.8));
    }
    let g = stand_in(&piece);
    for tree in 0..36 {
        let (x, z) = ((tree % 6) as f32 * 8.0, (tree / 6) as f32 * 8.0);
        let places = (0..16).map(|i| (x + (i % 4) as f32 + 0.5, z + (i / 4) as f32 + 0.5));
        let covered = places.filter(|p| height_at(&g, p.0, p.1) > 4.0).count();
        assert!(covered >= 4, "tree {tree}: {covered} of 16");
    }
}

/// What is inside a building's shell merges best with the shell.
#[test]
fn parts_that_share_a_partner_are_not_all_scored_again_at_each_merge() {
    for shell in [Vec3::new(30.0, 12.0, 30.0), Vec3::new(30.0, 0.5, 30.0)] {
        let (mut piece, unit) = (BakeScene::default(), unit_box());
        put(&mut piece, &unit, Vec3::ZERO, shell);
        for i in 0..400u32 {
            let place = Vec3::new((i * 7 % 29) as f32, (i % 11) as f32, (i * 13 % 28) as f32);
            put(&mut piece, &unit, place + 0.3, Vec3::splat(0.5));
        }
        for triangle_share in [0.02, 0.0] {
            LOOKS.set(0);
            let settings = StandInSettings {
                triangle_share,
                ..Default::default()
            };
            geometry(&piece, &settings).expect("a stand-in");
            let looks = LOOKS.get();
            assert!((400..400 * 6).contains(&looks), "{shell}: {looks}");
        }
    }
}
