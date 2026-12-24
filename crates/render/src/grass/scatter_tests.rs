use glam::{EulerRot, Mat3, Vec2, Vec3};

use super::mask::{Mask, Red};
use super::near;
use super::paint::Paint;
use super::scatter::{sow, Clump, Sowing, SIZE_CAP};
use super::surface::{CellAt, Surface, CELL};
use rusty_components::mesh::Vertex;

const SOWING: Sowing = Sowing {
    seed: 7,
    density: 4.0,
    size: 1.0,
    size_variation: 0.5,
};

/// A triangle of 20 m legs in the +x +z quarter, its red 0 at the origin and 1 at the far ends.
fn corner() -> (Vec<Vertex>, Vec<u32>) {
    let at = [[0.0, 0.0, 0.0], [0.0, 0.0, 20.0], [20.0, 0.0, 0.0]];
    let vertices = at.map(|p| {
        let mut v = Vertex::new(Vec3::from_array(p), Vec3::Y, [0.0; 2]);
        v.color = [if p == [0.0; 3] { 0 } else { 255 }, 0, 0, 255];
        v
    });
    (vertices.to_vec(), vec![0, 1, 2])
}

fn ground((vertices, indices): (Vec<Vertex>, Vec<u32>), turned: Mat3, slope: f32) -> Surface {
    Surface::new((vertices.into(), indices.into()), turned, slope)
}

fn cells(surface: &Surface) -> Vec<CellAt> {
    near(surface, Vec3::ZERO, 500.0)
}

fn all(surface: &Surface, sowing: &Sowing, mask: &Mask) -> Vec<Clump> {
    let cells = cells(surface).into_iter();
    cells
        .flat_map(|c| sow((surface, c), sowing, (mask, &Paint::default())))
        .collect()
}

/// Whatever its rank among them.
fn stands_in(clump: &Clump, all: &[Clump]) -> bool {
    let same = |c: &Clump| (c.at, c.turn_size) == (clump.at, clump.turn_size);
    all.iter().any(same)
}

fn tilted(degrees: f32) -> Mat3 {
    Mat3::from_euler(EulerRot::XYZ, 0.0, 0.0, degrees.to_radians())
}

#[test]
fn a_seed_grows_the_same_clumps_again_and_another_seed_others() {
    let grown = |seed| {
        let surface = ground(corner(), Mat3::IDENTITY, 45.0);
        all(&surface, &Sowing { seed, ..SOWING }, &Mask::Whole)
    };
    assert_eq!(grown(7), grown(7));
    assert_ne!(grown(7), grown(8));
}

#[test]
fn a_denser_field_keeps_the_clumps_it_had() {
    let surface = ground(corner(), Mat3::IDENTITY, 45.0);
    let grown = |density| all(&surface, &Sowing { density, ..SOWING }, &Mask::Whole);
    let (thin, thick) = (grown(2.0), grown(6.0));
    assert!(thick.len() > thin.len() * 2 && !thin.is_empty());
    assert!(thin.iter().all(|c| stands_in(c, &thick)));
}

#[test]
fn clumps_stand_on_the_surface_as_densely_as_asked() {
    let surface = ground(corner(), Mat3::IDENTITY, 45.0);
    let clumps = all(&surface, &SOWING, &Mask::Whole);
    // 200 m² at 4: each of the 6 cells it reaches rounds by chance.
    assert!((794..=806).contains(&clumps.len()), "{}", clumps.len());
    for clump in &clumps {
        let [x, y, z] = clump.at;
        assert!(x >= 0.0 && z >= 0.0 && x + z <= 20.0 + 1e-4, "{clump:?}");
        assert_eq!(y, 0.0);
        let size = (clump.turn_size >> 16) as f32 / 65535.0 * SIZE_CAP;
        assert!((0.499..=1.501).contains(&size), "{size}");
    }
    // No quarter of a cell is bare: the spread is even.
    for (x, z) in [(0.0, 0.0), (4.0, 0.0), (0.0, 4.0), (4.0, 4.0)] {
        let low = Vec2::new(x, z);
        let inside = |c: &&Clump| {
            let at = Vec2::new(c.at[0], c.at[2]) - low;
            at.min_element() >= 0.0 && at.max_element() < 4.0
        };
        let count = clumps.iter().filter(inside).count();
        assert!((56..=72).contains(&count), "{count} of 64");
    }
}

#[test]
fn a_cell_holds_only_its_own_square() {
    let surface = ground(corner(), Mat3::IDENTITY, 45.0);
    assert_eq!(cells(&surface).len(), 6 + 3, "its box; three hold nothing");
    for (x, z) in cells(&surface) {
        for clump in sow(
            (&surface, (x, z)),
            &SOWING,
            (&Mask::Whole, &Paint::default()),
        ) {
            let at = Vec2::new(clump.at[0], clump.at[2]) / CELL;
            assert!((at.floor() - Vec2::new(x as f32, z as f32)).length() == 0.0);
        }
    }
}

#[test]
fn a_wall_along_two_cells_edge_is_grown_once() {
    // The long one is wide: every cell tries it, those of the sliver of floor beside it too.
    for (long, area) in [(8.0, 32.0), (320.0, 1280.0)] {
        let wall = [[8.0, 0.0, 0.0], [8.0, 8.0, 0.0], [8.0, 0.0, long]];
        let floor = [[0.0, 0.0, 0.0], [0.0, 0.0, long], [0.01, 0.0, 0.0]];
        let at = [wall, floor].concat();
        let vertex = |&p: &[f32; 3]| Vertex::new(Vec3::from_array(p), Vec3::X, [0.0; 2]);
        let vertices = at.iter().map(vertex).collect();
        let surface = ground((vertices, vec![0, 1, 2, 3, 4, 5]), Mat3::IDENTITY, 90.0);
        let count = all(&surface, &SOWING, &Mask::Whole).len() as f32;
        let expected = area * SOWING.density;
        assert!((count - expected).abs() <= 24.0, "{count} of {expected}");
    }
}

#[test]
fn nothing_grows_past_the_slope_or_on_an_underside() {
    let grown = |turned, slope| all(&ground(corner(), turned, slope), &SOWING, &Mask::Whole).len();
    assert!(grown(tilted(30.0), 31.0) > 700);
    assert_eq!(grown(tilted(30.0), 29.0), 0);
    assert_eq!(grown(tilted(180.0), 90.0), 0, "a ceiling");
    let mirrored = Mat3::from_diagonal(Vec3::new(-1.0, 1.0, 1.0));
    assert!(
        grown(mirrored, 45.0) > 700,
        "a mirrored ground faces up still"
    );
}

#[test]
fn a_scaled_ground_keeps_the_density_a_square_metre() {
    let surface = ground(corner(), Mat3::from_diagonal(Vec3::splat(0.5)), 45.0);
    let count = all(&surface, &SOWING, &Mask::Whole).len();
    assert!((197..=203).contains(&count), "50 m² at 4: {count}");
}

#[test]
fn a_mask_thins_and_leaves_none_where_it_is_0() {
    let surface = ground(corner(), Mat3::IDENTITY, 45.0);
    let whole = all(&surface, &SOWING, &Mask::Whole);
    let red = |texels: [u8; 2]| {
        let (size, texels) = ((2, 1), texels.to_vec());
        Mask::Map(Red { size, texels }.into())
    };
    assert!(all(&surface, &SOWING, &red([0, 0])).is_empty());
    let right = all(&surface, &SOWING, &red([0, 255]));
    assert!(!right.is_empty() && right.len() < whole.len() / 2);
    assert!(
        right.iter().all(|c| c.at[0] > 5.0),
        "0 up to a quarter across"
    );
    assert!(
        right.iter().all(|c| stands_in(c, &whole)),
        "it moves no other"
    );
    let thinned = all(&surface, &SOWING, &Mask::Vertices);
    // The red averages 2/3 over the triangle.
    let share = thinned.len() as f32 / whole.len() as f32;
    assert!((share - 2.0 / 3.0).abs() < 0.06, "{share}");
}

#[test]
fn a_surface_with_nothing_to_grow_on_is_no_fault() {
    let nan = Vertex::new(Vec3::NAN, Vec3::Y, [0.0; 2]);
    let (mut vertices, _) = corner();
    vertices.push(nan);
    for indices in [vec![], vec![0], vec![0, 1, 9], vec![0, 1, 3], vec![1, 1, 1]] {
        let surface = ground((vertices.clone(), indices), Mat3::IDENTITY, 45.0);
        assert!(surface.span.is_none());
        assert!(all(&surface, &SOWING, &Mask::Whole).is_empty());
    }
    let level = ground(corner(), Mat3::IDENTITY, 45.0);
    let bare = Sowing {
        density: 0.0,
        ..SOWING
    };
    assert!(all(&level, &bare, &Mask::Whole).is_empty());
}

#[test]
fn a_cells_first_clumps_cover_it_as_evenly_as_all_and_rank_in_order() {
    let surface = ground(corner(), Mat3::IDENTITY, 45.0);
    let dense = Sowing {
        density: 16.0,
        ..SOWING
    };
    let clumps = sow(
        (&surface, (0, 0)),
        &dense,
        (&Mask::Whole, &Paint::default()),
    );
    assert!(clumps.windows(2).all(|w| w[0].rank <= w[1].rank));
    let last = clumps.last().unwrap().rank;
    assert!(clumps[0].rank < 100 && last > 65_400, "{last}");
    let first = &clumps[..clumps.len() / 4];
    for x in 0..4 {
        for z in 0..4 {
            let at = |c: &&Clump| (c.at[0] / 2.0, c.at[2] / 2.0);
            let here = first.iter().map(|c| at(&c));
            let here = here.filter(|&(cx, cz)| (cx as i32, cz as i32) == (x, z));
            let count = here.count();
            assert!((11..=21).contains(&count), "{count} of 16 in {x} {z}");
        }
    }
}

#[test]
fn a_clump_keeps_its_grounds_normal_and_place_on_the_chart() {
    let (mut vertices, indices) = corner();
    for v in &mut vertices {
        v.lightmap_uv = [v.position[0] / 20.0, v.position[2] / 20.0];
    }
    let flat = Vec3::new(2.0, 0.5, 1.0);
    for turned in [
        tilted(30.0),
        Mat3::from_diagonal(flat) * tilted(30.0),
        tilted(-30.0) * Mat3::from_diagonal(-Vec3::X + Vec3::Y + Vec3::Z),
    ] {
        let surface = ground((vertices.clone(), indices.clone()), turned, 60.0);
        let expected = (turned.inverse().transpose() * Vec3::Y).normalize();
        let clumps = all(&surface, &SOWING, &Mask::Whole);
        assert!(!clumps.is_empty());
        for clump in clumps {
            let part = |bits: u32| f32::from(bits as u16 as i16) / 32767.0;
            let (x, z) = (part(clump.normal), part(clump.normal >> 16));
            assert!((x - expected.x).abs() + (z - expected.z).abs() < 1e-3);
            let own = turned.inverse() * Vec3::from_array(clump.at) / 20.0;
            let uv = Vec2::new(
                (clump.lightmap_uv & 0xffff) as f32,
                (clump.lightmap_uv >> 16) as f32,
            );
            assert!((uv / 65535.0 - Vec2::new(own.x, own.z)).length() < 1e-3);
        }
    }
}
