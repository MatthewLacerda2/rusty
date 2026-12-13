//! A grid's rows list what [`LightGrid::near`] lists, in its order: the contract the GPU
//! tracer's next events walk by instead of the lists.

use glam::{UVec3, Vec3};

use super::super::rng::Rng;
use super::grid::{GridItem, LightGrid};

type Sphere = Option<(Vec3, f32)>;

/// `near`, read from the rows the way `rt/bake_emit.wgsl`'s `emitter_near` reads them.
fn from_rows(grid: &LightGrid, items: &[GridItem], p: Vec3) -> Vec<usize> {
    let f = grid.frame();
    let dims = UVec3::from_array(f.dims);
    let hi = f.origin + dims.as_vec3() * f.cell;
    let inside = f.filled && p.cmpge(f.origin).all() && p.cmple(hi).all();
    let cell = ((p - f.origin) / f.cell)
        .max(Vec3::ZERO)
        .min((dims.max(UVec3::ONE) - 1).as_vec3())
        .as_uvec3();
    let local = |item: &GridItem| match inside {
        true => item.cells.is_some_and(|(a, b)| {
            cell.cmpge(UVec3::from_array(a)).all() && cell.cmple(UVec3::from_array(b)).all()
        }),
        false => item.spills && p.cmpge(item.lo).all() && p.cmple(item.hi).all(),
    };
    let global = (0..items.len()).filter(|&i| items[i].global);
    global
        .chain((0..items.len()).filter(|&i| !items[i].global && local(&items[i])))
        .collect()
}

fn agree(spheres: Vec<Sphere>, clip: (Vec3, Vec3), points: &[Vec3]) {
    let grid = LightGrid::of(spheres.clone(), Some(clip));
    let items: Vec<_> = (spheres.iter().enumerate())
        .map(|(i, s)| grid.item(i, *s))
        .collect();
    for &p in points {
        let near: Vec<usize> = grid.near(p).collect();
        assert_eq!(from_rows(&grid, &items, p), near, "at {p}");
    }
}

fn points(rng: &mut Rng, lo: Vec3, hi: Vec3, n: usize) -> Vec<Vec3> {
    let mut draw = || Vec3::new(rng.next_f32(), rng.next_f32(), rng.next_f32());
    (0..n).map(|_| lo + (hi - lo) * draw()).collect()
}

#[test]
fn the_rows_list_what_near_lists_inside_and_past_the_cells() {
    let mut rng = Rng::new(3, 0, 0);
    let mut spheres: Vec<Sphere> = vec![None];
    for _ in 0..120 {
        let c = Vec3::new(rng.next_f32(), rng.next_f32() * 0.1, rng.next_f32()) * 120.0 - 10.0;
        spheres.push(Some((c, 1.0 + rng.next_f32() * 12.0)));
    }
    spheres.push(Some((Vec3::splat(f32::NAN), 2.0)));
    let clip = (Vec3::ZERO, Vec3::new(100.0, 8.0, 100.0));
    let at = points(&mut rng, Vec3::splat(-30.0), Vec3::splat(130.0), 3000);
    agree(spheres, clip, &at);
}

#[test]
fn the_rows_list_what_near_lists_when_the_grid_has_no_cells() {
    let mut rng = Rng::new(5, 0, 0);
    let spheres = vec![
        Some((Vec3::splat(50.0), 4.0)),
        None,
        Some((Vec3::ZERO, 1.0)),
    ];
    let clip = (Vec3::splat(500.0), Vec3::splat(600.0));
    let at = points(&mut rng, Vec3::splat(-5.0), Vec3::splat(60.0), 500);
    agree(spheres, clip, &at);
}

#[test]
fn the_lamps_a_point_can_pick_come_globals_first_then_by_index() {
    use super::super::input::{BakeLight, LightShape};
    use super::sources::lamp_weight;
    use rusty_scene::lighting::DiffuseModel;
    let mut rng = Rng::new(9, 0, 0);
    let lamp = |shape| BakeLight {
        shape,
        radiance: Vec3::ONE,
        bakes_direct: true,
        mask_channel: None,
    };
    let mut lights = Vec::new();
    for k in 0..90 {
        let position = Vec3::new(rng.next_f32() * 80.0, 3.0, rng.next_f32() * 80.0);
        let range = 2.0 + rng.next_f32() * 9.0;
        lights.push(lamp(match k % 30 {
            7 => LightShape::Directional {
                direction: Vec3::new(0.3, -1.0, 0.2).normalize(),
            },
            _ => LightShape::Point { position, range },
        }));
    }
    let grid = LightGrid::build(&lights, Some((Vec3::ZERO, Vec3::new(80.0, 6.0, 80.0))));
    let global = |i: usize| grid.item(i, None).global;
    for p in points(
        &mut rng,
        Vec3::new(-10.0, 0.0, -10.0),
        Vec3::splat(90.0),
        2000,
    ) {
        let w = |&i: &usize| lamp_weight(&lights[i], p, Vec3::Y, DiffuseModel::Lambert) > 0.0;
        let cpu: Vec<usize> = grid.near(p).filter(w).collect();
        let rows = (0..lights.len()).filter(|&i| global(i));
        let rows: Vec<usize> = rows
            .chain((0..lights.len()).filter(|&i| !global(i)))
            .filter(w)
            .collect();
        assert_eq!(rows, cpu, "at {p}");
    }
}
