//! A base camera and a `DepthOnly` overlay: each gets its lines, and the overlay's solids
//! cover the base's where they draw.

use glam::Vec3;

use super::fixture::{frame, plane, Frame, RES};
use rusty_components::CameraComponent;
use rusty_scene::{ClearFlags, Scene};

const OVERLAY: u8 = 1;

/// A base camera that skips the overlay layer, and, if `overlay`, a `DepthOnly` camera that
/// draws only it. Returns the scene and the base camera.
fn stacked(overlay: bool) -> (Scene, u32) {
    let mut scene = Scene::new();
    scene.skybox_path = String::new();
    let base = scene.add_entity("Base".into());
    let lens = CameraComponent {
        culling_mask: !(1 << OVERLAY),
        ..Default::default()
    };
    scene.world.set_camera(base, Some(lens));
    if overlay {
        let top = scene.add_entity("Overlay".into());
        let lens = CameraComponent {
            render_order: 1,
            clear_flags: ClearFlags::DepthOnly,
            culling_mask: 1 << OVERLAY,
            ..Default::default()
        };
        scene.world.set_camera(top, Some(lens));
    }
    (scene, base)
}

/// Lines of `mode`'s colour in the left and the right half.
fn halves(f: &Frame, mode: &str) -> (usize, usize) {
    let lines = if mode == "Wireframe" {
        f.whites()
    } else {
        f.pinks()
    };
    let left = lines.iter().filter(|p| p.0 < RES / 2).count();
    (left, lines.len() - left)
}

#[test]
fn gpu_the_base_and_its_overlay_are_both_lined_in_both_modes() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    for mode in ["Wireframe", "ShadedWireframe"] {
        let (mut scene, base) = stacked(true);
        plane(
            &mut scene,
            (Vec3::new(-0.2, 0.0, -3.0), Vec3::splat(0.1)),
            (0, false),
        );
        plane(
            &mut scene,
            (Vec3::new(0.2, 0.0, -1.0), Vec3::splat(0.05)),
            (OVERLAY, false),
        );
        let f = frame(&mut r, &mut scene, Some(base), mode);
        let (left, right) = halves(&f, mode);
        assert!(left > 10, "{mode}: the base's quad is lined ({left})");
        assert!(right > 10, "{mode}: the overlay's quad is lined ({right})");
    }
}

#[test]
fn gpu_an_overlay_that_draws_nothing_leaves_the_bases_lines() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    for mode in ["Wireframe", "ShadedWireframe"] {
        let (mut alone, base) = stacked(false);
        plane(
            &mut alone,
            (Vec3::new(-0.2, 0.0, -3.0), Vec3::splat(0.1)),
            (0, false),
        );
        let (mut empty, empty_base) = stacked(true);
        plane(
            &mut empty,
            (Vec3::new(-0.2, 0.0, -3.0), Vec3::splat(0.1)),
            (0, false),
        );
        let alone = frame(&mut r, &mut alone, Some(base), mode);
        let empty = frame(&mut r, &mut empty, Some(empty_base), mode);
        assert!(halves(&alone, mode).0 > 10);
        assert!(alone == empty, "{mode}: an empty overlay changed the lines");
    }
}

#[test]
fn gpu_an_overlays_solid_covers_the_bases_lines_behind_it() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    // The overlay's quad covers the base's wholly: the frame is the one of a lone quad.
    let (mut covered, base) = stacked(true);
    plane(
        &mut covered,
        (Vec3::new(0.0, 0.0, -3.0), Vec3::splat(0.1)),
        (0, false),
    );
    plane(
        &mut covered,
        (Vec3::new(0.0, 0.0, -1.5), Vec3::splat(0.1)),
        (OVERLAY, false),
    );
    let (mut lone, lone_base) = stacked(false);
    plane(
        &mut lone,
        (Vec3::new(0.0, 0.0, -1.5), Vec3::splat(0.1)),
        (0, false),
    );
    let covered = frame(&mut r, &mut covered, Some(base), "Wireframe");
    let lone = frame(&mut r, &mut lone, Some(lone_base), "Wireframe");
    assert!(lone.whites().len() > 40);
    assert!(
        covered == lone,
        "the base's lines showed through the overlay's quad"
    );
}
