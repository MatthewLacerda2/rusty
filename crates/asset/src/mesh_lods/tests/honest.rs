//! A level's error against what is missing from it, measured here the long way.

use glam::{Vec2, Vec3};

use super::shapes::Shape;
use super::{at, corners, counts, levelled, levels};
use crate::mesh_data::SubMesh;
use crate::mesh_lods::{drops::Drops, pieces::Pieces, source::Source};

/// The farthest corner of the boxes of `size` around `places` that `level` lacks from those it
/// has: a box's distance is its own formula.
fn missing(sub: &SubMesh, level: &[u32], places: &[Vec3], size: f32) -> f32 {
    let mut held = vec![false; places.len()];
    level.iter().for_each(|&i| held[i as usize / 24] = true);
    let kept: Vec<Vec3> = (places.iter().zip(&held).filter(|(_, held)| **held))
        .map(|(place, _)| *place)
        .collect();
    let off = |p: Vec3, place: &Vec3| {
        let past = (p - *place).abs() - Vec3::splat(size * 0.5);
        past.max(Vec3::ZERO).length()
    };
    let gone = (0..sub.vertices.len()).filter(|i| !held[i / 24]);
    gone.map(|i| {
        let to = kept.iter().map(|place| off(at(sub, i as u32), place));
        to.fold(f32::MAX, f32::min)
    })
    .fold(0.0, f32::max)
}

#[test]
fn the_error_of_a_mesh_of_boxes_is_how_far_the_missing_ones_are() {
    let jitter = |i: usize, k: usize| ((i * 7919 + k * 104_729) % 1000) as f32 / 250.0;
    let places: Vec<Vec3> = (0..500)
        .map(|i| Vec3::new(jitter(i, 1), jitter(i * 13, 2), jitter(i * 31, 3)))
        .collect();
    let boxes = (places.iter()).fold(Shape::default(), |s, &at| s.cube(at, 0.05, 1));
    let sub = levelled(boxes.sub_mesh());
    assert!(counts(&sub).len() >= 5, "{:?}", counts(&sub));
    for level in levels(&sub) {
        let far = missing(&sub, &level.indices, &places, 0.05);
        assert!(level.error >= far - 1e-4, "{} for {far}", level.error);
        assert!(
            level.error <= far * 1.05 + 1e-4,
            "{} for {far}",
            level.error
        );
    }
}

/// What `sub` without the piece of vertex `first` says it strays.
pub(super) fn error_without(sub: &SubMesh, first: u32) -> f32 {
    let source = Source::of(sub).unwrap();
    let pieces = Pieces::of(&source);
    let mut drops = Drops::of(&source, &pieces);
    drops.drop_piece(pieces.piece(&[first]));
    drops.error(&[drops.left_of(source.indices)], 0.0)
}

/// Two metres a side, at z = `off`, after `shape`.
fn with_sheet(shape: Shape, off: f32) -> (SubMesh, u32) {
    let sheet = |p: Vec2| (Vec3::new(p.x * 2.0, p.y * 2.0, off), Vec3::Z, p);
    let sub = shape.grid((1, 1), sheet).sub_mesh();
    let first = sub.vertices.len() as u32 - 4;
    (sub, first)
}

/// Its corners and edges touch the frame that stays, and its middle is a hole.
#[test]
fn a_pane_out_of_its_frame_is_an_error_of_half_its_opening() {
    let bar = |s: Shape, (x, y, wide, high): (f32, f32, f32, f32)| {
        s.boxed(Vec3::new(x, y, 0.0), Vec3::new(wide, high, 0.1), 4)
    };
    let frame = [
        (1.0, 0.0, 2.1, 0.1),
        (1.0, 2.0, 2.1, 0.1),
        (0.0, 1.0, 0.1, 2.1),
        (2.0, 1.0, 0.1, 2.1),
    ];
    let (sub, pane) = with_sheet(frame.into_iter().fold(Shape::default(), bar), 0.0);
    let error = error_without(&sub, pane);
    assert!(error > 0.9 && error <= 0.95, "{error}");
}

#[test]
fn a_poster_flat_on_a_wall_is_an_error_of_half_its_width() {
    let wall = Shape::default().cube(Vec3::Z * -5.0, 10.0, 8);
    let (sub, poster) = with_sheet(wall, 0.01);
    let error = error_without(&sub, poster);
    assert!((error - 0.5f32.sqrt()).abs() < 1e-4, "{error}");
}

/// Seats of a cushion, a back, two arms, four legs and eight bolts, in one mesh.
#[test]
fn a_merged_row_of_seats_reaches_a_tenth_of_its_triangles() {
    let seat = |s: Shape, i: usize| {
        let to = |x: f32, y: f32, z: f32| Vec3::new(i as f32 * 0.6 + x, y, z);
        let s = s.boxed(to(0.0, 0.45, 0.0), Vec3::new(0.5, 0.1, 0.5), 6);
        let s = s.boxed(to(0.0, 0.8, 0.25), Vec3::new(0.5, 0.6, 0.08), 6);
        let sides = [-0.25, 0.25];
        let s = sides.iter().fold(s, |s, &x| {
            s.boxed(to(x, 0.65, 0.0), Vec3::new(0.05, 0.05, 0.5), 2)
        });
        let feet = sides
            .iter()
            .flat_map(|&x| sides.map(|z| (x * 0.8, z * 0.8)));
        feet.fold(s, |s, (x, z)| {
            let s = s.boxed(to(x, 0.2, z), Vec3::new(0.04, 0.4, 0.04), 1);
            let s = s.boxed(to(x, 0.38, z), Vec3::splat(0.05), 1);
            s.boxed(to(x, 0.51, z), Vec3::splat(0.03), 1)
        })
    };
    let sub = levelled((0..30).fold(Shape::default(), seat).sub_mesh());
    let full = sub.indices.len() / 3;
    let tenth = levels(&sub)
        .iter()
        .find(|l| l.indices.len() / 3 * 10 <= full);
    let tenth = tenth.expect("a level of a tenth");
    assert!(tenth.error < 0.5, "within a seat: {}", tenth.error);
    let spread = |t: &[u32]| {
        let [a, b, c] = corners(&sub, t);
        (b - a).cross(c - a).length()
    };
    assert!(tenth.indices.chunks_exact(3).all(|t| spread(t) > 0.0));
}
