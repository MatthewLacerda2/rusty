//! A level's error against what is missing from it, measured here the long way.

use glam::{Vec2, Vec3};

use super::shapes::Shape;
use super::{at, corners, counts, levelled, levels};
use crate::mesh_data::SubMesh;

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

/// Its corners and edges touch the frame that stays, and its middle is a hole.
#[test]
fn a_pane_out_of_its_frame_is_an_error_of_half_its_opening() {
    let bar = |s: Shape, from: Vec3, to: Vec3| {
        let (middle, size) = ((from + to) * 0.5, (to - from).abs() + Vec3::splat(0.1));
        s.boxed(middle, size, 4)
    };
    let pane = |p: Vec2| (Vec3::new(p.x, p.y, 0.0) * 2.0, Vec3::Z, p);
    let [a, b, c, d] =
        [(0, 0), (2, 0), (2, 2), (0, 2)].map(|(x, y)| Vec3::new(x as f32, y as f32, 0.0));
    let frame = [
        (a, b),
        (b, c),
        (c, d),
        (d, a),
        (Vec3::X, Vec3::new(1.0, 2.0, 0.0)),
    ];
    let shape = frame
        .iter()
        .fold(Shape::default(), |s, &(from, to)| bar(s, from, to));
    let sub = shape.grid((1, 1), pane).sub_mesh();
    let first = sub.vertices.len() as u32 - 4;
    let source = crate::mesh_lods::source::Source::of(&sub).unwrap();
    let pieces = crate::mesh_lods::pieces::Pieces::of(&source);
    let mut drops = crate::mesh_lods::drops::Drops::of(&source, &pieces);
    drops.drop_piece(pieces.piece(&[first]));
    let error = drops.error(&[drops.left_of(source.indices)], 0.0);
    assert!(error > 0.4 && error < 0.75, "{error}");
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
