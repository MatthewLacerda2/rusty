use glam::Vec3;

use super::fixture::{balls, eye, fresh, FULL, SIDE};
use crate::test_gpu::headless_or_skip;

/// The most any channel differs by, and the share of pixels that differ by more than 8.
fn apart(a: &[u8], b: &[u8]) -> (u8, f32) {
    let most = |(a, b): (&[u8], &[u8])| a.iter().zip(b).map(|(a, b)| a.abs_diff(*b)).max();
    let each = a.chunks(4).zip(b.chunks(4)).filter_map(most);
    let (most, many) = each.fold((0, 0), |(m, n), d| (d.max(m), n + u32::from(d > 8)));
    (most, many as f32 / (SIDE * SIDE) as f32)
}

#[test]
fn gpu_a_far_ball_draws_fewer_triangles_and_looks_the_same() {
    let Some(mut r) = headless_or_skip(SIDE, SIDE) else {
        return;
    };
    for fixed in [false, true] {
        let (mut scene, ids) = balls(&[Vec3::ZERO]);
        scene.world.set_static(ids[0], fixed);
        let mut saved = Vec::new();
        for z in [0.5, 1.5, 6.0, 20.0, 60.0] {
            let at = (&scene, &eye(z));
            let (full, whole) = fresh(&mut r, at, 0.0);
            let (coarse, c) = fresh(&mut r, at, 1.0);
            assert_eq!(
                (whole.mesh_lod_draws, whole.mesh_lod_triangles_saved),
                (0, 0)
            );
            let (most, many) = apart(&full, &coarse);
            eprintln!("z {z}: saved {}, {most} {many}", c.mesh_lod_triangles_saved);
            assert!(many < 0.004, "{z} m: {many} of the pixels differ");
            saved.push(c.mesh_lod_triangles_saved);
        }
        assert_eq!(saved[0], 0, "inside its bounds");
        assert!(saved.is_sorted() && saved[4] > FULL * 3 / 4, "{saved:?}");
    }
}
