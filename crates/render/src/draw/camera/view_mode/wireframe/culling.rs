//! The ID pass culls as the forward pass does: a culled face draws no line and hides none.

use glam::Vec3;

use super::fixture::{frame, plane, quad, RES};

/// The base quad's frame with a second plane at `wall_depth`, facing the camera or not.
fn with_wall(away: bool, size: Vec3) -> Option<(super::fixture::Frame, super::fixture::Frame)> {
    let mut r = crate::test_gpu::headless_or_skip(RES, RES)?;
    let (mut alone, cam) = quad(3.0, 0.1);
    let (mut walled, wall_cam) = quad(3.0, 0.1);
    plane(&mut walled, (Vec3::new(0.0, 0.0, -2.0), size), (0, away));
    let alone = frame(&mut r, &mut alone, Some(cam), "Wireframe");
    let walled = frame(&mut r, &mut walled, Some(wall_cam), "Wireframe");
    Some((alone, walled))
}

#[test]
fn gpu_a_one_sided_wall_seen_from_behind_draws_no_line_and_hides_none() {
    let Some((alone, behind)) = with_wall(true, Vec3::splat(0.04)) else {
        return;
    };
    assert!(!alone.whites().is_empty());
    assert!(alone == behind, "the culled wall changed the quad's lines");
}

#[test]
fn gpu_the_same_wall_facing_the_camera_is_lined_and_hides_the_quad() {
    let Some((alone, facing)) = with_wall(false, Vec3::splat(0.04)) else {
        return;
    };
    assert!(
        alone != facing,
        "a wall facing the camera changes the lines"
    );
}

#[test]
fn gpu_a_mirrored_mesh_is_lined_as_shaded_shows_it() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let (mut plain, cam) = quad(3.0, 0.1);
    let (mut mirrored, mirror_cam) = quad(3.0, 0.1);
    let id = mirrored.find_entity_by_name("Quad").expect("the quad");
    mirrored.world.transform_mut(id).unwrap().scale = Vec3::new(-0.1, 0.1, 0.1);
    let plain = frame(&mut r, &mut plain, Some(cam), "Wireframe");
    let mirrored = frame(&mut r, &mut mirrored, Some(mirror_cam), "Wireframe");
    assert!(plain.whites().len() > 40);
    // A mirrored quad is the same square, its diagonal the other way.
    let edges = |f: &super::fixture::Frame| f.whites().len();
    assert!(
        edges(&plain).abs_diff(edges(&mirrored)) <= 2,
        "{} vs {}",
        edges(&plain),
        edges(&mirrored)
    );
}
