//! An object held to a level or biased.

use glam::Vec3;

use super::fixture::{balls, eye, shot, view, FULL, SIDE};
use crate::test_gpu::headless_or_skip;

#[test]
fn gpu_an_object_draws_and_casts_the_level_it_is_held_to() {
    let Some(mut r) = headless_or_skip(SIDE, SIDE) else {
        return;
    };
    for fixed in [false, true] {
        let (mut scene, ids) = balls(&[Vec3::ZERO]);
        scene.world.set_static(ids[0], fixed);
        let mut view = view(&r);
        let mut drawn = |force, bias, threshold| {
            let mut mesh = scene.world.mesh_mut(ids[0]).unwrap();
            (mesh.force_mesh_lod, mesh.mesh_lod_bias) = (force, bias);
            drop(mesh);
            let (_, c) = shot(&mut r, &mut view, (&scene, &eye(6.0)), threshold);
            let seen = FULL - c.mesh_lod_triangles_saved;
            let cast = &r.shadow_renderer.drawn;
            // An edit of a kept static draws its maps again that frame.
            assert!(!cast.is_empty(), "static {fixed}: {force} {bias}");
            let alike = cast.iter().all(|&(n, _)| u64::from(n / 3) == seen);
            assert!(alike, "static {fixed}: {cast:?}, not {seen}");
            seen
        };
        let picked = drawn(-1, 1.0, 1.0);
        assert!(picked < FULL);
        assert_eq!(drawn(0, 1.0, 1.0), FULL);
        let held = [1, 2, 3].map(|level| drawn(level, 1.0, 0.0));
        assert!(
            held.is_sorted_by(|a, b| a > b) && held[0] < FULL,
            "{held:?}"
        );
        let last = drawn(4, 1.0, 0.0);
        assert_eq!(
            drawn(7, 1.0, 0.0),
            last.min(drawn(6, 1.0, 1.0)),
            "the coarsest"
        );
        assert_eq!(drawn(-1, 0.0, 1.0), FULL);
        assert!(drawn(-1, 8.0, 1.0) < picked);
        // From the full mesh, as no slack holds a coarser one.
        drawn(0, 1.0, 1.0);
        assert_eq!(drawn(-1, 1.0, 1.0), picked);
    }
}
