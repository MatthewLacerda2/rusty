//! Traces through a scene's tree on the GPU: given rays (the tests) or one per pixel
//! from a camera, timed (`camera`, `make ray-scene`).

mod camera;

pub use camera::{measure, Measure};
pub use rusty_rays::probe::{Clock, PerRay};

#[cfg(test)]
use glam::Vec3;

#[cfg(test)]
use super::walk::Hit;
use crate::Renderer;
#[cfg(test)]
use rusty_scene::Scene;

/// How tall, before its object's scale, each shape is that rays hit in place of a mesh.
pub fn stand_in_heights(r: &mut Renderer, scene: &rusty_scene::Scene) -> Vec<f32> {
    r.extract_scene(scene);
    r.take_rays(scene, Some(u32::MAX));
    r.release_rays();
    let Some(rs) = r.retained.scene(scene.id()) else {
        return Vec::new();
    };
    let worn = rs.objects().filter_map(|(_, o)| rs.ray_meshes.of(o));
    let roots = worn.filter_map(|worn| {
        let tree = rs.ray_meshes.shape(worn.mesh)?.tree();
        tree.nodes.first().copied()
    });
    roots.map(|root| root.hi[1] - root.lo[1]).collect()
}

#[cfg(test)]
pub(crate) fn read(r: &Renderer, buffer: &wgpu::Buffer) -> Vec<u8> {
    rusty_rays::probe::read((&r.device, &r.queue), buffer)
}

/// Each ray's closest hit, and whether `trace_any` saw something, from the GPU.
#[cfg(test)]
pub(crate) fn trace(
    r: &mut Renderer,
    scene: &Scene,
    rays: &[(Vec3, Vec3, f32)],
) -> Vec<(Option<Hit>, bool)> {
    trace_tops(r, scene, rays, false)
}

/// [`trace`]; with `moving`, through the group SSR takes for both tops.
#[cfg(test)]
pub(crate) fn trace_tops(
    r: &mut Renderer,
    scene: &Scene,
    rays: &[(Vec3, Vec3, f32)],
    moving: bool,
) -> Vec<(Option<Hit>, bool)> {
    if moving {
        r.take_rays(scene, Some(u32::MAX))
            .expect("the scene was extracted");
        r.release_rays();
    }
    r.ray_tree(scene).expect("the scene was extracted");
    let tree = &r.retained.scene(scene.id()).expect("extracted").rays;
    let support = &r.retained.ray_support;
    rusty_rays::probe::trace((&r.device, &r.queue), support, (tree, moving), rays)
}
