//! Slabs before a camera entity, for `"Overdraw"`'s tests.

use super::super::gpu_fixture::shot;
use glam::Vec3;
use rusty_components::{MaterialAsset, MaterialComponent, RenderMode};
use rusty_scene::create::{create_entity, Primitive};
use rusty_scene::Scene;

/// `heat` of `forward/view_inputs.wgsl`, in the bytes the target writes.
fn heat(t: f32) -> [u8; 3] {
    let x = t.clamp(0.0, 1.0) * 4.0;
    let stops = [
        [0.1, 0.1, 0.1],
        [0.0, 0.0, 1.0],
        [0.0, 1.0, 0.0],
        [1.0, 1.0, 0.0],
        [1.0, 0.0, 0.0],
    ];
    let i = (x.floor() as usize).min(3);
    let f = x - i as f32;
    std::array::from_fn(|k| {
        let c = stops[i][k] + (stops[i + 1][k] - stops[i][k]) * f;
        (c * 255.0).round() as u8
    })
}

/// What a pixel of `n` layers reads: black for none, the ramp's top at 8.
pub(super) fn layers(n: u32) -> [u8; 3] {
    match n {
        0 => [0; 3],
        n => heat(n as f32 / 8.0),
    }
}

/// An empty scene and its camera entity.
pub(super) fn empty() -> (Scene, u32) {
    let mut scene = Scene::new();
    scene.skybox_path = String::new();
    let cam = scene.add_entity("Camera".into());
    scene.world.set_camera(cam, Some(Default::default()));
    (scene, cam)
}

/// A slab square to the camera at depth `z`, covering the middle of the frame.
pub(super) fn slab(scene: &mut Scene, name: &str, z: f32, asset: Option<MaterialAsset>) -> u32 {
    let id = create_entity(scene, name, Some(Primitive::Box));
    {
        let mut t = scene.world.transform_mut(id).unwrap();
        (t.position, t.scale) = (Vec3::new(0.0, 0.0, z), Vec3::new(4.0, 4.0, 0.05));
    }
    if let Some(asset) = asset {
        scene.materials.insert(name.into(), asset);
        let material = Some(MaterialComponent::new(name));
        scene.world.set_material(id, material);
    }
    id
}

pub(super) fn glass() -> MaterialAsset {
    MaterialAsset {
        render_mode: RenderMode::Transparent,
        alpha: 0.3,
        ..MaterialAsset::default()
    }
}

/// A cutout whose every texel is below its cutoff.
pub(super) fn holey() -> MaterialAsset {
    MaterialAsset {
        render_mode: RenderMode::Cutout,
        alpha: 0.0,
        alpha_cutoff: 0.5,
        ..MaterialAsset::default()
    }
}

pub(super) fn read(r: &mut crate::Renderer, scene: &mut Scene, cam: u32) -> [u8; 3] {
    shot(r, scene, Some(cam), "Overdraw")
}

/// Screen-space AO on the camera: the forward pass primes while `Renderer::depth_priming` holds.
pub(super) fn with_prepass(scene: &mut Scene, cam: u32) {
    let mut post = rusty_scene::create::default_post_processing();
    post.ssao.active = true;
    scene.world.set_post_processing(cam, Some(post));
}

/// A material of its own: it sorts after the default one within a depth bucket.
pub(super) fn red() -> MaterialAsset {
    MaterialAsset {
        base_color: [1.0, 0.0, 0.0],
        ..MaterialAsset::default()
    }
}
