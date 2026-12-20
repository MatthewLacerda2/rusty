//! The moving objects' top: a second, small top over the shared mesh trees, packed and
//! walked after the static one, regathered on a frame one moved and written in place, so
//! the static top never rebuilds for it. Only `moving_bind_group`'s header names it.

use glam::Vec3;

use super::ahead::Ahead;
use super::build::Node;
use super::gpu::{count, GpuTree, NODE};
use super::top::{self, Header, Instance, Placed, Roots};
use super::{camera_layers, RayTree, Rebuilt, Resident};
use crate::gpu::ops::CountedQueue as _;
use crate::scene::{RenderObject, RenderScene};
use crate::Renderer;
use rusty_scene::{Scene, SceneId};

#[derive(Default)]
pub(super) struct Moving {
    pub placed: Vec<Placed>,
    /// Slots and centres, for the probe blends.
    pub centres: Vec<(u32, Vec3)>,
    fresh: bool,
    layers: Option<u32>,
    generation: u64,
}

/// `super::traced`, of a rigid object that is not static.
pub(super) fn moving_traced(o: &RenderObject, layers: u32) -> bool {
    let layer = rusty_scene::layer_in_mask(o.layer, layers);
    !o.is_static && o.shown && o.resident && !o.palette && !o.moving && layer
}

impl RayTree {
    pub(crate) fn touch_moving(&mut self) {
        self.moving.fresh = false;
    }

    pub(crate) fn moving_generation(&self) -> u64 {
        self.moving.generation
    }

    pub(crate) fn moving_centres(&self) -> &[(u32, Vec3)] {
        &self.moving.centres
    }

    pub fn moving_bind_group(&self) -> Option<&wgpu::BindGroup> {
        self.gpu.as_ref().map(|g| &g.moving_group)
    }

    /// `Some` when the moving objects changed; `true` when a mesh tree joined.
    fn regather(
        &mut self,
        rs: &RenderScene,
        scene: &Scene,
        (resident, ahead): (Resident, Ahead),
        built: &mut Rebuilt,
    ) -> Option<bool> {
        let layers = camera_layers(scene);
        if self.moving.fresh && self.moving.layers == Some(layers) {
            return None;
        }
        let (mut placed, mut centres, mut geometry) = (Vec::new(), Vec::new(), false);
        for (id, o) in rs
            .dynamic_objects()
            .filter(|(_, o)| moving_traced(o, layers))
        {
            let Some(p) = Placed::of(o) else {
                continue;
            };
            if let Some(fresh) = self.keep_mesh((id, o.mesh), scene, (resident, &mut *ahead)) {
                built.meshes += u32::from(fresh);
                geometry = true;
            }
            centres.push((p.slot, o.centre(o.bounds)));
            placed.push(p);
        }
        (self.moving.fresh, self.moving.layers) = (true, Some(layers));
        if placed == self.moving.placed && !geometry {
            return None;
        }
        self.keep_moving(placed, centres);
        Some(geometry)
    }

    fn clear_moving(&mut self) -> bool {
        self.moving.fresh = false;
        let held = !self.moving.placed.is_empty();
        if held {
            self.keep_moving(Vec::new(), Vec::new());
        }
        held
    }

    fn keep_moving(&mut self, placed: Vec<Placed>, centres: Vec<(u32, Vec3)>) {
        (self.moving.placed, self.moving.centres) = (placed, centres);
        self.moving.generation += 1;
    }

    #[cfg(test)]
    pub(crate) fn moving_count(&self) -> usize {
        self.moving.placed.len()
    }
}

impl Renderer {
    /// Empty unless `on`.
    pub(super) fn refresh_moving(&mut self, id: SceneId, scene: &Scene, on: bool) -> Option<()> {
        let held = &self.retained.scene(id)?.rays;
        if held.held || held.refused() {
            return Some(());
        }
        let mut tree = std::mem::take(&mut self.retained.scene_mut(id)?.rays);
        let mut built = Rebuilt::default();
        let changed = if on {
            let mut prebuilt = std::mem::take(&mut self.retained.ray_meshes);
            let rs = self.retained.scene(id)?;
            let resident = |h| self.gpu_mesh_of(h).map(|g| g.revision);
            let meshes = &self.retained.meshes;
            let mut ahead = |h, rev| prebuilt.remove(&(meshes.id(h).clone(), rev));
            let changed = tree.regather(rs, scene, (&resident, &mut ahead), &mut built);
            self.retained.ray_meshes = prebuilt;
            changed
        } else {
            tree.clear_moving().then_some(false)
        };
        let meshes = tree.meshes.iter().map(|(&h, (_, t))| (h, t));
        let (roots, _) = top::roots(meshes);
        let placed = &tree.moving.placed;
        let in_place = changed == Some(false)
            && (tree.gpu.as_mut()).is_some_and(|g| g.moving(&self.queue, &roots, placed));
        if changed.is_some() && !in_place {
            self.upload_rays(&mut tree, false, id);
        }
        self.frame_counters.ray_moving_rebuilds += u32::from(changed.is_some());
        self.frame_counters.ray_mesh_builds += built.meshes;
        self.retained.scene_mut(id)?.rays = tree;
        Some(())
    }
}

impl GpuTree {
    /// After the static top; `false` without room.
    fn moving(&mut self, queue: &wgpu::Queue, roots: &Roots, placed: &[Placed]) -> bool {
        let at = self.after;
        let moving = &top::top(roots, placed, at);
        let end = moving.end(at);
        let room = u64::from(end.node) <= count::<Node>(&self.nodes)
            && u64::from(end.instance) <= count::<Instance>(&self.instances)
            && u64::from(end.face) <= count::<u32>(&self.faces);
        if !room {
            return false;
        }
        let write = |b: &wgpu::Buffer, offset: u64, bytes: &[u8]| {
            if !bytes.is_empty() {
                queue.counted_write_buffer(b, offset, bytes);
            }
        };
        let nodes = bytemuck::cast_slice(&moving.nodes);
        write(&self.nodes, NODE * u64::from(at.node), nodes);
        let instance = std::mem::size_of::<Instance>() as u64 * u64::from(at.instance);
        let instances = bytemuck::cast_slice(&moving.instances);
        write(&self.instances, instance, instances);
        let faces = bytemuck::cast_slice(&moving.faces);
        write(&self.faces, 4 * u64::from(at.face), faces);
        let header = Header {
            instances: end.instance,
            moving: moving.root,
            ..self.header_value
        };
        queue.counted_write_buffer(&self.moving_header, 0, bytemuck::bytes_of(&header));
        true
    }
}
