//! A probe's capture shows a mesh's own colours only where its material asks for them.

use glam::Vec3;

use crate::ibl::cubemap_capture::CaptureSky;
use crate::ibl::faces::CubemapFace;
use crate::test_gpu::{headless_or_skip, paint, show_paint};
use crate::Renderer;
use rusty_scene::create::{create_entity, Primitive};
use rusty_scene::Scene;

/// A white static box before +X, under a white ambient, its vertices `color`.
fn room(color: [u8; 4], asks: bool) -> Scene {
    let mut scene = Scene::new();
    (scene.ambient_color, scene.ambient_intensity) = (Vec3::ONE, 1.0);
    let id = create_entity(&mut scene, "Box", Some(Primitive::Box));
    let mut t = scene.world.transform_mut(id).unwrap();
    (t.position, t.scale) = (Vec3::X * 4.0, Vec3::splat(4.0));
    drop(t);
    scene.world.set_static(id, true);
    paint(&mut scene, id, |_| color);
    show_paint(&mut scene, id, asks);
    scene
}

fn seen(r: &mut Renderer, scene: &Scene) -> Vec3 {
    let sky = CaptureSky::Drawn;
    let (capture, _) = r.capture_static_cubemap_inner(scene, Vec3::ZERO, 8, sky);
    capture.face(CubemapFace::PosX)[8 * 4 + 4]
}

#[test]
fn gpu_a_probe_captures_a_meshs_colours_only_where_its_material_asks() {
    let Some(mut r) = headless_or_skip(8, 8) else {
        return;
    };
    let green = [0, 255, 0, 255];
    let white = seen(&mut r, &room([255; 4], true));
    let ignored = seen(&mut r, &room(green, false));
    let asked = seen(&mut r, &room(green, true));
    assert!(white.min_element() > 0.05, "the box is lit: {white}");
    assert_eq!(ignored, white);
    assert!(
        asked.y > 0.5 * white.y && asked.x < 0.3 * white.x,
        "{asked} against {white}"
    );
}
