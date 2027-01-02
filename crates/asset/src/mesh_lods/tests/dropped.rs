//! Which pieces go, and when.

use std::collections::BTreeSet;

use glam::{Mat4, Vec2, Vec3};

use super::shapes::Shape;
use super::{counts, levelled, levels};
use crate::mesh_data::SkinData;
use crate::MaterialRange;

/// Each box of one cut, by its number: what `level` still has of them, and every one whole.
fn held(level: &[u32], first: u32) -> BTreeSet<u32> {
    let boxes = level.iter().filter(|&&i| i >= first);
    let boxes: Vec<u32> = boxes.map(|i| (i - first) / 24).collect();
    let held: BTreeSet<u32> = boxes.iter().copied().collect();
    assert_eq!(held.len() * 36, boxes.len(), "a box is cut");
    held
}

fn stud(shape: Shape, at: Vec3) -> Shape {
    shape.cube(at, 0.06, 1)
}

/// A 10 m wall facing z, with `studs` on it in a grid.
fn wall(studs: usize) -> Shape {
    let wall = Shape::default().cube(Vec3::Z * -5.0, 10.0, 8);
    let place = |i: usize| Vec3::new((i % 20) as f32, (i / 20) as f32, 0.0) * 0.4;
    (0..studs).fold(wall, |s, i| stud(s, place(i) - Vec3::new(4.0, 4.0, 0.0)))
}

#[test]
fn a_mesh_of_boxes_halves_by_whole_boxes_and_none_comes_back() {
    let place = |i: usize| Vec3::new((i % 20) as f32, (i / 20 % 15) as f32, (i / 300) as f32);
    let boxes = (0..3000).fold(Shape::default(), |s, i| s.cube(place(i), 0.2, 1));
    let sub = levelled(boxes.sub_mesh());
    assert_eq!(counts(&sub), [18000, 9000, 4500, 2244, 1116, 552, 276]);
    let held: Vec<_> = (levels(&sub).iter()).map(|l| held(&l.indices, 0)).collect();
    assert!(held.windows(2).all(|w| w[1].is_subset(&w[0])));
    // What went turned nothing: a mirror's row still gets lighter.
    assert!(levels(&sub).iter().all(|l| l.turn < 1e-3));
}

#[test]
fn a_stud_on_a_wall_goes_before_a_post_of_its_size_off_it() {
    let first = wall(0).sub_mesh().vertices.len() as u32;
    let sub = levelled(stud(wall(400), Vec3::Z * 3.0).sub_mesh());
    let held: Vec<_> = (levels(&sub).iter())
        .map(|l| held(&l.indices, first))
        .collect();
    assert!(held.iter().all(|held| held.contains(&400)), "the post");
    assert!(held.last().unwrap().len() < 20, "{held:?}");
}

#[test]
fn a_poster_flat_on_a_wall_goes_after_the_studs_that_stand_out_of_it() {
    let poster = |p: Vec2| (Vec3::new(p.x * 2.0, p.y * 2.0, 0.01), Vec3::Z, p);
    let sub = wall(400).grid((1, 1), poster).sub_mesh();
    let first = sub.vertices.len() as u32 - 4;
    let sub = levelled(sub);
    assert!(levels(&sub)[1].error > 0.01 && levels(&sub)[1].error < 0.1);
    for level in levels(&sub) {
        assert!(level.indices.iter().any(|&i| i >= first), "{}", level.error);
    }
}

/// Bones 0 and 1; the one box of bone 1 touches boxes of bone 0, and would walk away from them.
#[test]
fn a_piece_on_a_bone_of_its_own_stays() {
    let boxes = (0..100).fold(Shape::default(), |s, i| stud(s, Vec3::X * 0.1 * i as f32));
    let mut sub = boxes.sub_mesh();
    let own = 50 * 24..51 * 24;
    for (i, v) in sub.vertices.edit().iter_mut().enumerate() {
        let bone = u32::from(own.contains(&i));
        *v = v.with_skin([bone, 0, 0, 0], [1.0, 0.0, 0.0, 0.0]);
    }
    sub.skin = Some(SkinData {
        bind_global: vec![Mat4::IDENTITY; 2],
        ..SkinData::default()
    });
    assert!(super::honest::error_without(&sub, 50 * 24).is_infinite());
    let sub = levelled(sub);
    assert_eq!(counts(&sub), [600, 300, 144, 72]);
    for level in levels(&sub) {
        assert!(level.indices.iter().any(|&i| own.contains(&(i as usize))));
    }
}

#[test]
fn a_material_whose_every_piece_went_keeps_an_empty_run() {
    let round = super::shapes::sphere();
    let wall = round.indices.len() as u32;
    let mut sub = (0..7)
        .fold(Shape::default(), |s, i| {
            stud(s, Vec3::new(1.0, 0.1 * i as f32, 0.0))
        })
        .sub_mesh();
    let studs = sub.indices.iter().map(|i| i + round.vertices.len() as u32);
    let indices: Vec<u32> = round.indices.iter().copied().chain(studs).collect();
    let vertices: Vec<_> = round
        .vertices
        .iter()
        .chain(sub.vertices.iter())
        .copied()
        .collect();
    (sub.indices, sub.vertices) = (indices.into(), vertices.into());
    let end = sub.indices.len() as u32;
    let range = |indices, m| MaterialRange {
        indices,
        material: Some(m),
    };
    sub.ranges = vec![range(0..wall, 0), range(wall..end, 1)];
    let sub = levelled(sub);
    let last = levels(&sub).last().unwrap();
    assert!(!last.runs[0].is_empty() && last.runs[1].is_empty());
    let lods = sub.lods.as_ref().unwrap();
    assert!(lods.fits(sub.vertices.len(), 2));
}

/// A folded strip has nothing to thin, and is most of its mesh: the level it leaves is under the
/// next one's target, and the list goes on past that.
#[test]
fn the_levels_go_on_after_one_big_piece_went() {
    let fold = |p: Vec2| {
        let ridge = (p.x * 300.0).round() as i32 % 2;
        let at = Vec3::new(p.x * 0.05, ridge as f32 * 0.05, p.y * 0.05);
        (at + Vec3::Y * 0.07, Vec3::Y, p)
    };
    let boxes = (0..22).fold(Shape::default(), |s, i| s.cube(Vec3::X * i as f32, 0.1, 1));
    let sub = levelled(boxes.grid((300, 1), fold).sub_mesh());
    assert_eq!(counts(&sub), [264, 108]);
}
