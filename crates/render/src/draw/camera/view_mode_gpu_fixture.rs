//! A lit wall seen by a graded camera entity, for the view-mode tests.

use glam::Vec3;

use crate::{readback, RenderView, Renderer, OFFSCREEN_FORMAT};
use rusty_components::{LightComponent, MaterialAsset, MaterialComponent};
use rusty_scene::create::{create_entity, default_light, default_post_processing, Primitive};
use rusty_scene::view_mode::ViewMode;
use rusty_scene::{Camera, Scene};

pub(super) const RES: u32 = 32;
pub(super) const ALBEDO: [f32; 3] = [0.8, 0.2, 0.2];

/// A wall facing the camera entity, a lamp before it, flat ambient, and a camera post volume
/// that tonemaps and exposes.
pub(super) fn wall() -> (Scene, u32) {
    let mut scene = Scene::new();
    scene.skybox_path = String::new();
    let id = create_entity(&mut scene, "Wall", Some(Primitive::Box));
    {
        let mut t = scene.world.transform_mut(id).unwrap();
        (t.position, t.scale) = (Vec3::new(0.0, 0.0, -3.0), Vec3::new(8.0, 8.0, 0.2));
    }
    let asset = MaterialAsset {
        base_color: ALBEDO,
        metallic: 0.25,
        roughness: 0.6,
        emissive: [0.0, 0.5, 0.0],
        ..MaterialAsset::default()
    };
    scene.materials.insert("Wall".into(), asset);
    let material = Some(MaterialComponent::new("Wall"));
    scene.world.set_material(id, material);
    let lamp = scene.add_entity("Lamp".into());
    scene.world.transform_mut(lamp).unwrap().position = Vec3::new(0.0, 0.0, -1.5);
    let light = LightComponent {
        intensity: 5.0,
        cast_shadows: false,
        ..default_light()
    };
    scene.world.set_light(lamp, Some(light));
    let cam = scene.add_entity("Camera".into());
    scene.world.set_camera(cam, Some(Default::default()));
    let mut post = default_post_processing();
    post.exposure.fixed_ev = 2.0;
    scene.world.set_post_processing(cam, Some(post));
    (scene, cam)
}

pub(super) fn centre(r: &mut Renderer, scene: &Scene) -> [u8; 3] {
    let mut view = RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, RES, RES);
    let out = view.color_target_view().unwrap();
    r.render(
        &mut view,
        scene,
        &Camera::new(Vec3::ZERO, -90.0, 0.0),
        &out,
        false,
    );
    let px =
        readback::read_texture_rgba8(&r.device, &r.queue, view.color_target().unwrap(), RES, RES);
    let i = ((RES / 2 * RES + RES / 2) * 4) as usize;
    [px[i], px[i + 1], px[i + 2]]
}

pub(super) fn shot(r: &mut Renderer, scene: &mut Scene, cam: Option<u32>, mode: &str) -> [u8; 3] {
    scene
        .cameras
        .view_modes
        .set(cam, ViewMode::parse(mode).unwrap());
    centre(r, scene)
}

/// 3 of 255: measured on lavapipe (worst seen 1); a desktop GPU's is owed.
pub(super) fn near(got: [u8; 3], want: [u8; 3], what: &str) {
    let close = (0..3).all(|k| got[k].abs_diff(want[k]) <= 3);
    assert!(close, "{what}: got {got:?}, want about {want:?}");
}

pub(super) fn srgb(linear: [f32; 3]) -> [u8; 3] {
    linear.map(|c| (rusty_core::color::linear_to_srgb(c) * 255.0).round() as u8)
}
