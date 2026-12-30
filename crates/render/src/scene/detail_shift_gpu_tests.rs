//! A detail layer shifted per object, drawn: far copies seen alike, one batch.

use glam::Vec3;

use super::fixture::{fresh, held, RES};
use crate::test_gpu::headless_or_skip;
use crate::{RenderView, Renderer, OFFSCREEN_FORMAT};
use rusty_components::{DetailLayer, LodGroupComponent, MaterialAsset, MaterialComponent};
use rusty_scene::create::{create_entity, Primitive};
use rusty_scene::{Camera, Scene};

/// Whole units apart: both stand on the same bits of a float.
const APART: Vec3 = Vec3::new(64.0, 0.0, 0.0);

fn row(shift_per_object: bool, is_static: bool) -> Scene {
    let map = rusty_test_support::temp::dir().join("shift_3252.png");
    let blots =
        |x: u32, y: u32| [[20, 128, 128, 128], [230, 128, 128, 128]][(x / 3 + y / 5) as usize % 2];
    let blots = image::RgbaImage::from_fn(16, 16, |x, y| image::Rgba(blots(x, y)));
    blots.save(&map).unwrap();
    let mut scene = Scene::new();
    scene.skybox_path = String::new();
    (scene.ambient_color, scene.ambient_intensity) = (Vec3::ONE, 1.0);
    let detail = DetailLayer {
        map: Some(map.to_string_lossy().into_owned().into()),
        shift_per_object,
        ..DetailLayer::default()
    };
    let wall = MaterialAsset {
        base_color: [0.5; 3],
        detail: Some(detail),
        ..MaterialAsset::default()
    };
    scene.materials.insert("wall".into(), wall);
    for at in [Vec3::ZERO, APART] {
        let id = create_entity(&mut scene, "House", Some(Primitive::Box));
        scene.world.transform_mut(id).unwrap().position = at;
        let worn = MaterialComponent::new("wall".to_string());
        scene.world.set_material(id, Some(worn));
        scene.world.set_static(id, is_static);
    }
    scene
}

/// The view from `at`, and its draw calls.
fn seen(r: &mut Renderer, scene: &Scene, at: Vec3) -> (Vec<u8>, u32) {
    let mut view = RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, RES, RES);
    let out = view.color_target_view().unwrap();
    r.render(&mut view, scene, &Camera::new(at, -90.0, 0.0), &out, false);
    let texture = view.color_target().unwrap();
    let px = crate::readback::read_texture_rgba8(&r.device, &r.queue, texture, RES, RES);
    (px, r.frame_counters.draw_calls)
}

fn differing(a: &[u8], b: &[u8]) -> usize {
    a.iter().zip(b).filter(|(a, b)| a.abs_diff(**b) > 8).count()
}

#[test]
fn gpu_copies_show_other_parts_of_a_shifted_detail_in_as_many_draws() {
    let Some(mut r) = headless_or_skip(RES, RES) else {
        return;
    };
    let near = Vec3::Z * 1.6;
    let mut copies = |shifts, is_static| {
        let scene = row(shifts, is_static);
        let [a, b] = [near, APART + near].map(|at| seen(&mut r, &scene, at).0);
        assert!(a.iter().any(|&c| c != a[0]), "a wall is seen");
        let all = seen(&mut r, &scene, APART * 0.5 + Vec3::Z * 60.0);
        (differing(&a, &b), all.1)
    };
    let (off, draws) = copies(false, true);
    // Lavapipe: 6, along the edges.
    assert!(off < 40, "{off} channels: the same wall twice");
    let (on, shifted_draws) = copies(true, true);
    assert!(on > 400, "{on} of {} channels differ", RES * RES * 4);
    assert_eq!(shifted_draws, draws, "the copies still batch");
    let (moving, _) = copies(true, false);
    assert!(moving < 40, "{moving}: one that may move is not shifted");
}

#[test]
fn gpu_an_edited_lod_group_moves_its_levels_marks() {
    let Some(mut r) = headless_or_skip(RES, RES) else {
        return;
    };
    let mut scene = row(true, true);
    let ids = scene.world.ids_with_mesh();
    let [group, level] = [ids[0], ids[1]];
    scene.set_parent(level, Some(group)).unwrap();
    r.extract_scene(&scene);
    let apart = held(&r, &scene);
    for listed in [true, false] {
        let mut lod = LodGroupComponent::default();
        lod.levels[0].renderers.extend(listed.then_some(level));
        scene.world.set_lod_group(group, Some(lod));
        r.extract_scene(&scene);
        let kept = held(&r, &scene);
        assert!(kept == fresh(&mut r, &scene), "listed: {listed}");
        assert_eq!(kept == apart, !listed);
    }
}
