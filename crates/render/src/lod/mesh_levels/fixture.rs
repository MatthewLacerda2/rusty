use std::sync::Arc;

use glam::Vec3;

use crate::{RenderCounters, RenderView, Renderer};
use rusty_asset::SubMesh;
use rusty_components::mesh::primitives::generate_sphere;
use rusty_scene::create::{create_entity, Primitive};
use rusty_scene::{Camera, Scene};

pub(crate) const SIDE: u32 = 256;

pub(crate) const FULL: u64 = 4608;

/// A metre's radius, cut 48 by 48, and its levels as an import makes them.
pub(crate) fn sphere() -> SubMesh {
    let (vertices, indices) = generate_sphere(1.0, 48, 48);
    let mut sub = SubMesh {
        id: "Ball".into(),
        vertices: vertices.into(),
        indices: indices.into(),
        ranges: Vec::new(),
        skin: None,
        clips: Vec::new(),
        node_name: None,
        clusters: None,
        lods: None,
    };
    rusty_asset::mesh_lods::apply(&mut sub, true);
    sub
}

pub(crate) fn ball(scene: &mut Scene, sub: &SubMesh, at: Vec3) -> u32 {
    let id = create_entity(scene, "Ball", Some(Primitive::Sphere));
    let mut mesh = scene.world.mesh_mut(id).unwrap();
    mesh.primitive_type = "Asset".into();
    mesh.asset_ref = Some("test://ball".into());
    (mesh.vertices, mesh.indices) = (sub.vertices.clone(), sub.indices.clone());
    mesh.revision = Default::default();
    mesh.lods = Some((mesh.revision, Arc::clone(sub.lods.as_ref().unwrap())));
    drop(mesh);
    scene.world.transform_mut(id).unwrap().position = at;
    id
}

/// A sun, no sky, and a ball at each of `at`.
pub(crate) fn balls(at: &[Vec3]) -> (Scene, Vec<u32>) {
    let mut scene = Scene::new();
    scene.skybox_path = String::new();
    rusty_scene::create::create_live_light(&mut scene, "Sun", Primitive::DirectionalLight);
    let sub = sphere();
    let ids = at.iter().map(|&at| ball(&mut scene, &sub, at)).collect();
    (scene, ids)
}

pub(crate) fn eye(z: f32) -> Camera {
    Camera::new(Vec3::Z * z, -90.0, 0.0)
}

pub(crate) fn view(r: &Renderer) -> RenderView {
    RenderView::offscreen(&r.device, crate::OFFSCREEN_FORMAT, SIDE, SIDE)
}

/// A new view's first frame.
pub(crate) fn fresh(
    r: &mut Renderer,
    at: (&Scene, &Camera),
    threshold: f32,
) -> (Vec<u8>, RenderCounters) {
    let mut view = view(r);
    shot(r, &mut view, at, threshold)
}

pub(crate) fn shot(
    r: &mut Renderer,
    view: &mut RenderView,
    (scene, cam): (&Scene, &Camera),
    threshold: f32,
) -> (Vec<u8>, RenderCounters) {
    r.quality.mesh_lod_threshold = threshold;
    let out = view.color_target_view().unwrap();
    r.render(view, scene, cam, &out, false);
    let target = view.color_target().unwrap();
    let px = crate::readback::read_texture_rgba8(&r.device, &r.queue, target, SIDE, SIDE);
    (px, r.frame_counters)
}
