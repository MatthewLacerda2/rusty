use glam::{Mat4, Vec3};

use super::fixture::{balls, eye, fresh, shot, view, FULL, SIDE};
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

#[test]
fn gpu_a_mesh_cut_in_clusters_is_tested_whole_at_a_coarser_level() {
    let Some(mut r) = crate::test_gpu::culling::culling_or_skip(SIDE, SIDE) else {
        return;
    };
    let (mut scene, ids) = balls(&[Vec3::ZERO]);
    let mut mesh = scene.world.mesh_mut(ids[0]).unwrap();
    let positions: Vec<_> = mesh.vertices.iter().map(|v| v.position).collect();
    let mut indices = mesh.indices.to_vec();
    let clusters = rusty_asset::clusters::build(&positions, &mut indices, &[]).expect("big");
    mesh.indices = indices.into();
    mesh.clusters = Some((mesh.revision, std::sync::Arc::new(clusters)));
    drop(mesh);
    for (z, clustered) in [(2.0, true), (20.0, false)] {
        let mut view = view(&r);
        let mut frames = |r: &mut _, threshold| {
            shot(r, &mut view, (&scene, &eye(z)), threshold);
            shot(r, &mut view, (&scene, &eye(z)), threshold)
        };
        let (coarse, c) = frames(&mut r, 1.0);
        assert_eq!(c.cluster_draws > 0, clustered, "{z}");
        assert_eq!(c.hiz_tested, 1, "{z}");
        assert!(apart(&frames(&mut r, 0.0).0, &coarse).1 < 0.004, "{z}");
    }
}

#[test]
fn gpu_a_capture_draws_the_full_mesh() {
    let Some(mut r) = headless_or_skip(SIDE, SIDE) else {
        return;
    };
    let (scene, _) = balls(&[Vec3::ZERO]);
    let mut view = view(&r);
    let (_, c) = shot(&mut r, &mut view, (&scene, &eye(30.0)), 1.0);
    assert!(c.mesh_lod_draws == 1);
    r.render_capture_face(&mut view, &scene, &eye(30.0)).send();
    assert_eq!(r.frame_counters.mesh_lod_draws, 0);
}

#[test]
fn gpu_a_skinned_mesh_is_measured_where_its_pose_stands() {
    let Some(mut r) = headless_or_skip(SIDE, SIDE) else {
        return;
    };
    let posed = |pose: Mat4| {
        let (mut scene, ids) = balls(&[Vec3::ZERO]);
        let rig = crate::frustum::gpu_tests::skinned_sphere(Vec3::ZERO);
        let mut mesh = scene.world.mesh_mut(ids[0]).unwrap();
        let (revision, lods) = mesh.lods.clone().unwrap();
        for v in mesh.vertices_mut() {
            *v = v.with_skin([0; 4], [1.0, 0.0, 0.0, 0.0]);
        }
        (mesh.revision, mesh.lods) = (revision, Some((revision, lods)));
        (mesh.skin, mesh.bind_palette) = (rig.skin, rig.bind_palette);
        mesh.pose_palette = vec![pose];
        drop(mesh);
        scene
    };
    let mut saved = |pose, z| {
        let c = fresh(&mut r, (&posed(pose), &eye(z)), 1.0).1;
        assert_eq!(c.visible_entities, 1);
        c.mesh_lod_triangles_saved
    };
    let (near, far) = (
        saved(Mat4::IDENTITY, 3.0),
        saved(Mat4::from_translation(Vec3::Z * -30.0), 3.0),
    );
    assert!(near < far, "{near} {far}");
    let grown = saved(Mat4::from_scale(Vec3::splat(10.0)), 43.0);
    // As near: 33 m from its bounds.
    let plain = saved(Mat4::IDENTITY, 34.0);
    assert!(
        grown < plain,
        "ten times as large, ten times the error: {grown} {plain}"
    );
}

#[test]
fn gpu_a_shader_that_moves_vertices_has_them_all() {
    let baked = crate::passes::hiz::waves_gpu_tests::waves("levels");
    let Some(mut r) = headless_or_skip(SIDE, SIDE) else {
        return;
    };
    let (mut scene, ids) = balls(&[Vec3::ZERO]);
    let key = scene.ensure_material_key(ids[0]).unwrap();
    assert_eq!(fresh(&mut r, (&scene, &eye(30.0)), 1.0).1.mesh_lod_draws, 1);
    scene.materials.get_mut(&key).unwrap().shader = Some(baked.0.clone());
    assert_eq!(fresh(&mut r, (&scene, &eye(30.0)), 1.0).1.mesh_lod_draws, 0);
}

#[test]
fn gpu_a_polished_ball_keeps_more_triangles_than_a_rough_one() {
    let Some(mut r) = headless_or_skip(SIDE, SIDE) else {
        return;
    };
    for fixed in [false, true] {
        let (mut scene, ids) = balls(&[Vec3::ZERO]);
        scene.world.set_static(ids[0], fixed);
        let key = scene.ensure_material_key(ids[0]).unwrap();
        let mut view = view(&r);
        // An edit of its values alone, which derives no object again.
        let saved = [0.9, 0.0, 0.25].map(|roughness| {
            scene.materials.get_mut(&key).unwrap().roughness = roughness;
            let c = shot(&mut r, &mut view, (&scene, &eye(30.0)), 1.0).1;
            c.mesh_lod_triangles_saved
        });
        assert!(saved[1] < saved[0] * 2 / 3, "static {fixed}: {saved:?}");
        assert_eq!(saved[0], saved[2], "static {fixed}");
    }
}
