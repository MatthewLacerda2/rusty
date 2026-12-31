use glam::Vec3;

use super::{Occupancy, Solid, CELL};

fn build(solids: &[Solid], cell: f32) -> Option<Occupancy> {
    Occupancy::build_capped(solids, cell, 1_000_000)
}

fn is_solid(occ: &Occupancy, p: Vec3) -> bool {
    let cell = occ.cell_of(p);
    cell.is_some_and(|c| occ.solid_cell(c.map(|v| v as i64)))
}

fn floor_and_cube() -> Occupancy {
    let solids = [
        Solid::cuboid(Vec3::new(-5.0, -0.5, -5.0), Vec3::new(5.0, 0.0, 5.0)),
        Solid::cuboid(Vec3::new(-0.5, 0.0, -0.5), Vec3::new(0.5, 1.0, 0.5)),
    ];
    build(&solids, CELL).expect("something solid")
}

#[test]
fn a_convex_solid_is_filled_inside() {
    let occ = floor_and_cube();
    assert!(is_solid(&occ, Vec3::new(0.1, 0.6, 0.1)), "inside the cube");
    assert!(is_solid(&occ, Vec3::new(3.0, -0.2, 3.0)), "inside the slab");
    assert!(!is_solid(&occ, Vec3::new(3.0, 1.0, 3.0)), "the air");
    assert!(
        !is_solid(&occ, Vec3::new(50.0, 0.0, 0.0)),
        "off the grid is open"
    );
}

#[test]
fn a_mesh_solid_marks_only_its_surface() {
    let mut shell = Solid::cuboid(Vec3::splat(-3.0), Vec3::splat(3.0));
    shell.convex = false;
    let occ = build(&[shell], CELL).unwrap();
    assert!(is_solid(&occ, Vec3::new(0.0, 2.9, 0.0)));
    assert!(!is_solid(&occ, Vec3::ZERO));
}

#[test]
fn malformed_triangles_are_skipped() {
    let bad = Solid {
        vertices: vec![Vec3::ZERO, Vec3::NAN, Vec3::X],
        triangles: vec![[0, 1, 2], [0, 2, 9]],
        convex: true,
        collider: true,
    };
    let good = Solid::cuboid(Vec3::ZERO, Vec3::ONE);
    let occ = build(&[bad.clone(), good], CELL).unwrap();
    assert!(is_solid(&occ, Vec3::splat(0.5)));
    assert!(build(&[], CELL).is_none());
}

#[test]
fn a_huge_level_is_gridded_coarser() {
    let slab = Solid::cuboid(Vec3::ZERO, Vec3::new(400.0, 4.0, 400.0));
    let occ = Occupancy::build_capped(&[slab], CELL, 100_000).unwrap();
    assert!(occ.cell > CELL);
    assert!(occ.dims.iter().product::<usize>() <= 100_000);
    assert!(is_solid(&occ, Vec3::new(200.0, 2.0, 200.0)));
}

#[test]
fn a_huge_scaled_box_does_not_overflow_the_count() {
    let huge = Solid::cuboid(Vec3::splat(-1.0e18), Vec3::splat(1.0e18));
    let occ = Occupancy::build_capped(&[huge], CELL, 100_000).unwrap();
    assert!(occ.dims.iter().product::<usize>() <= 100_000);
    let beyond = Solid::cuboid(Vec3::splat(-3.0e38), Vec3::splat(3.0e38));
    assert!(Occupancy::build_capped(&[beyond], CELL, 100_000).is_none());
}
