use glam::camera::rh::proj::directx;
use glam::camera::rh::view::look_to_mat4;
use glam::{Mat4, Vec3};

use super::{CasterIndex, Casts};
use crate::Frustum;

fn next(state: &mut u64) -> f32 {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    (*state >> 40) as f32 / (1u64 << 24) as f32
}

/// `n` boxes from a tenth of a metre to a few metres across, over a 200 m level.
fn level(n: usize, seed: u64) -> Vec<(u32, (Vec3, Vec3))> {
    let mut s = seed;
    let mut v = |scale: f32| Vec3::new(next(&mut s), next(&mut s), next(&mut s)) * scale;
    (0..n as u32)
        .map(|id| {
            let lo = v(200.0) - Vec3::new(0.0, 100.0, 0.0);
            (id, (lo, lo + v(4.0) + Vec3::splat(0.1)))
        })
        .collect()
}

fn volumes(at: Vec3, range: f32) -> Vec<Mat4> {
    let face = directx::perspective(std::f32::consts::FRAC_PI_2, 1.0, 0.05, range);
    let spot = directx::perspective(0.6, 1.0, 0.05, range);
    let mut out: Vec<Mat4> = [Vec3::X, -Vec3::X, Vec3::Z, -Vec3::Z]
        .map(|d| face * look_to_mat4(at, d, Vec3::Y))
        .into_iter()
        .collect();
    out.push(face * look_to_mat4(at, Vec3::Y, Vec3::Z));
    out.push(face * look_to_mat4(at, -Vec3::Y, Vec3::Z));
    out.push(spot * look_to_mat4(at, Vec3::new(1.0, -1.0, 0.3), Vec3::Y));
    let sun = look_to_mat4(at, Vec3::new(-0.3, -1.0, 0.2), Vec3::Z);
    out.push(directx::orthographic(-30.0, 30.0, -30.0, 30.0, -150.0, 150.0) * sun);
    out.push(Mat4::ZERO);
    out
}

fn reached(index: &CasterIndex, view_proj: Mat4) -> Vec<u32> {
    let mut hits = Vec::new();
    index.visit(&Frustum::from_view_proj(view_proj), |e| {
        hits.push(index.id(e))
    });
    hits.sort_unstable();
    hits
}

#[test]
fn the_index_reaches_every_caster_a_light_volume_keeps() {
    for (n, seed) in [(1, 7), (5, 11), (300, 3), (2000, 1874)] {
        let boxes = level(n, seed);
        let index = CasterIndex::build(
            boxes
                .iter()
                .map(|&(id, b)| ((id, 0), Some(b), Casts::Baked)),
        );
        assert_eq!(index.len(), n);
        let mut s = seed * 31 + 1;
        for _ in 0..12 {
            let at = Vec3::new(
                next(&mut s) * 200.0,
                next(&mut s) * 10.0,
                next(&mut s) * 200.0,
            );
            for view_proj in volumes(at, 2.0 + next(&mut s) * 20.0) {
                let frustum = Frustum::from_view_proj(view_proj);
                let hits = reached(&index, view_proj);
                for &(id, (lo, hi)) in &boxes {
                    if frustum.intersects_aabb(lo, hi) {
                        assert!(hits.binary_search(&id).is_ok(), "{n}: {id} missed");
                    }
                }
                assert!(hits.windows(2).all(|w| w[0] < w[1]), "an entry twice");
            }
        }
    }
}

#[test]
fn a_small_volume_reaches_few_of_a_large_level() {
    let boxes = level(6000, 20);
    let index = CasterIndex::build(
        boxes
            .iter()
            .map(|&(id, b)| ((id, 0), Some(b), Casts::Baked)),
    );
    let at = Vec3::new(100.0, 2.0, 100.0);
    let face = directx::perspective(std::f32::consts::FRAC_PI_2, 1.0, 0.05, 9.0);
    let hits = reached(&index, face * look_to_mat4(at, Vec3::X, Vec3::Y));
    assert!(hits.len() < 200, "{} of 6000 reached", hits.len());
}

#[test]
fn an_entity_is_answered_for_only_under_the_bounds_it_was_indexed_with() {
    let a = (Vec3::ZERO, Vec3::ONE);
    let nan = (Vec3::ZERO, Vec3::new(f32::NAN, 1.0, 1.0));
    let mut index = CasterIndex::build(
        [
            ((4, 0), Some(a), Casts::Baked),
            ((9, 0), Some(nan), Casts::Baked),
            ((7, 0), None, Casts::Posed),
        ]
        .into_iter(),
    );
    assert_eq!(index.len(), 1, "a box that is not finite is left out");
    assert_eq!(index.entry(4, Some(a)), Some(0));
    assert_eq!(index.entry(4, Some((Vec3::ZERO, Vec3::splat(2.0)))), None);
    assert_eq!(
        index.entry(4, None),
        None,
        "unbounded: tested by every volume"
    );
    assert_eq!(
        (index.entry(9, Some(nan)), index.entry(5, Some(a))),
        (None, None)
    );
    let nowhere = [Frustum::from_view_proj(directx::orthographic(
        90.0, 91.0, 90.0, 91.0, 0.0, 1.0,
    ))];
    assert!(index.near(&nowhere).is_empty());
    assert_eq!(index.unanswered().collect::<Vec<_>>(), [9, 7]);
    assert_eq!(index.per_frame(&nowhere, &[Casts::EachFrame]), [7]);
    let around_a = directx::orthographic(-2.0, 2.0, -2.0, 2.0, 0.1, 10.0);
    let around_a = around_a * look_to_mat4(Vec3::new(0.5, 0.5, 5.0), -Vec3::Z, Vec3::Y);
    assert_eq!(reached(&index, around_a), [4]);
    index.touch(4);
    assert_eq!((index.entry(4, Some(a)), index.strays()), (None, 1));
    assert!(
        reached(&index, around_a).is_empty(),
        "a touched entry's bounds are old"
    );
    assert_eq!(index.unanswered().collect::<Vec<_>>(), [9, 7, 4]);
    let empty = CasterIndex::build(std::iter::empty());
    let mut hits = 0;
    empty.visit(&Frustum::from_view_proj(Mat4::ZERO), |_| hits += 1);
    assert_eq!(hits, 0);
}

#[test]
fn a_view_gathers_the_casters_of_a_frame_near_it_and_every_posed_one() {
    let near = (Vec3::ZERO, Vec3::ONE);
    let far = (Vec3::splat(50.0), Vec3::splat(51.0));
    let objects = [
        ((1, 0), Some(near), Casts::EachFrame),
        ((2, 0), Some(far), Casts::EachFrame),
        ((3, 0), Some(near), Casts::Baked),
        ((4, 0), Some(far), Casts::Posed),
        ((5, 0), Some(near), Casts::ByView),
    ];
    let index = CasterIndex::build(objects.into_iter());
    let lens = directx::orthographic(-2.0, 2.0, -2.0, 2.0, 0.1, 10.0);
    let view = lens * look_to_mat4(Vec3::new(0.5, 0.5, 5.0), -Vec3::Z, Vec3::Y);
    let per_frame = |wanted: &[Casts]| {
        let mut ids = index.per_frame(&[Frustum::from_view_proj(view)], wanted);
        ids.sort_unstable();
        ids
    };
    assert_eq!(per_frame(&[Casts::EachFrame]), [1, 4]);
    assert_eq!(per_frame(&[Casts::EachFrame, Casts::ByView]), [1, 4, 5]);
}
