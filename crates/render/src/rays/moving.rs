//! The moving objects' top: a second, small top over the shared mesh trees, walked after
//! the static one, regathered on a frame one moved and written in place (`place.rs`), so
//! the static top is never rebuilt or uploaded again for it.

use crate::gpu::ops::{remade, KeptList};
use std::collections::BTreeSet;

use glam::Vec3;

use super::ahead::Ahead;
use super::mesh::MeshTree;
use super::top::Placed;
use super::{RayTree, Rebuilt, Resident};
use crate::scene::{MeshHandle, RayMeshes, RenderObject, RenderScene};
use crate::Renderer;
use rusty_components::mesh::MeshRevision;
use rusty_scene::{Scene, SceneId};

#[derive(Default)]
pub(super) struct Moving {
    pub placed: Vec<Placed>,
    /// Slots and centres of those a hit shades, for the probe blends.
    pub centres: Vec<(u32, Vec3)>,
    fresh: bool,
    layers: Option<u32>,
    generation: u64,
}

/// `super::traced`, of a rigid object that is not static.
pub(super) fn moving_traced(o: &RenderObject, layers: u32, shapes: &RayMeshes) -> bool {
    !o.is_static && super::hit(o, layers, shapes)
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

    /// Whether the moving objects on `layers` changed.
    fn regather(
        &mut self,
        (rs, layers): (&RenderScene, u32),
        scene: &Scene,
        (resident, ahead): (Resident, Ahead),
        built: &mut Rebuilt,
    ) -> bool {
        if self.moving.fresh && self.moving.layers == Some(layers) {
            return false;
        }
        remade(KeptList::RayMovingTree);
        let (mut placed, mut centres, mut geometry) = (Vec::new(), Vec::new(), false);
        let shapes = &rs.ray_meshes;
        for (id, o) in rs
            .dynamic_objects()
            .filter(|(_, o)| moving_traced(o, layers, shapes))
        {
            let Some(p) = Placed::of(o, shapes) else {
                continue;
            };
            let source = (id, p.mesh, shapes);
            if let Some(fresh) = self.keep_mesh(source, scene, (resident, &mut *ahead)) {
                built.meshes += u32::from(fresh);
                geometry = true;
            }
            if p.seen {
                centres.push((p.slot, o.centre(o.bounds)));
            }
            placed.push(p);
        }
        (self.moving.fresh, self.moving.layers) = (true, Some(layers));
        if placed == self.moving.placed && !geometry {
            return false;
        }
        self.keep_moving(placed, centres);
        true
    }

    fn clear_moving(&mut self) -> bool {
        self.moving.fresh = false;
        let held = !self.moving.placed.is_empty();
        if held {
            remade(KeptList::RayMovingTree);
            self.keep_moving(Vec::new(), Vec::new());
        }
        held
    }

    fn keep_moving(&mut self, placed: Vec<Placed>, centres: Vec<(u32, Vec3)>) {
        (self.moving.placed, self.moving.centres) = (placed, centres);
        self.moving.generation += 1;
    }

    pub(super) fn used(&self) -> BTreeSet<MeshHandle> {
        let placed = self.placed.iter().chain(&self.moving.placed);
        placed.map(|p| p.mesh).collect()
    }

    /// Kept mesh trees `placed` names and the GPU lacks.
    pub(super) fn missing(&self, placed: &[Placed]) -> Vec<MeshHandle> {
        let Some(gpu) = &self.gpu else {
            return Vec::new();
        };
        let mut missing: Vec<MeshHandle> = placed
            .iter()
            .map(|p| p.mesh)
            .filter(|h| self.meshes.contains_key(h) && !gpu.roots.contains_key(h))
            .collect();
        missing.sort_unstable();
        missing.dedup();
        missing
    }

    #[cfg(test)]
    pub(crate) fn moving_count(&self) -> usize {
        self.moving.placed.len()
    }
}

impl Renderer {
    /// Those on `layers`, empty with `None`; refused, retried once they shrank.
    pub(super) fn refresh_moving(
        &mut self,
        id: SceneId,
        scene: &Scene,
        layers: Option<u32>,
    ) -> Option<()> {
        if self.retained.scene(id)?.rays.held {
            return Some(());
        }
        let mut tree = std::mem::take(&mut self.retained.scene_mut(id)?.rays);
        let mut built = Rebuilt::default();
        let before = tree.moving.placed.len();
        let changed = if let Some(layers) = layers {
            let mut prebuilt = std::mem::take(&mut self.retained.ray_meshes);
            let rs = self.retained.scene(id)?;
            let resident = |h| self.traced_revision(rs, h);
            let meshes = &self.retained.meshes;
            let mut ahead = |h, rev| prebuilt.remove(&(meshes.id(h).clone(), rev));
            let changed = tree.regather((rs, layers), scene, (&resident, &mut ahead), &mut built);
            self.retained.ray_meshes = prebuilt;
            changed
        } else {
            tree.clear_moving()
        };
        let written = tree.gpu.as_ref().is_none_or(|g| g.moving_written);
        let mut rebuilt = changed || (!written && !tree.refused());
        if tree.refused() {
            if changed && tree.moving.placed.len() < before {
                self.upload_rays(&mut tree, false, id);
            }
        } else if rebuilt {
            match self.place_moving(&mut tree) {
                Some(grown) => self.frame_counters.ray_tree_growths += grown,
                None => {
                    self.upload_rays(&mut tree, false, id);
                    rebuilt = changed;
                }
            }
        }
        self.frame_counters.ray_moving_rebuilds += u32::from(rebuilt);
        self.frame_counters.ray_mesh_builds += built.meshes;
        self.retained.scene_mut(id)?.rays = tree;
        Some(())
    }

    /// The growths it took; `None` when it must go whole.
    fn place_moving(&self, tree: &mut RayTree) -> Option<u32> {
        let gpu = (&self.device, &self.queue, &self.retained.ray_support);
        let missing = tree.missing(&tree.moving.placed);
        let RayTree {
            meshes,
            moving,
            gpu: held,
            ..
        } = tree;
        let joined: Vec<(MeshHandle, MeshRevision, &MeshTree)> = (missing.iter())
            .filter_map(|h| meshes.get(h).map(|(rev, t)| (*h, *rev, &**t)))
            .collect();
        held.as_mut()?.moving(gpu, &joined, &moving.placed)
    }
}
