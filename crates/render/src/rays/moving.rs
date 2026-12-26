//! The moving objects' top: a second, small top over the shared mesh trees, walked after
//! the static one, regathered on a frame one moved and written in place (`gpu/place.rs`), so
//! the static top is never rebuilt or uploaded again for it.

use crate::gpu::ops::{remade, KeptList};
use std::collections::BTreeSet;

use glam::Vec3;

use super::ahead::Ahead;
use super::hardware::Top;
use super::top::Placed;
use super::{RayTree, Rebuilt, Resident, TRIES};
use crate::scene::{MeshHandle, RayMeshes, RenderObject, RenderScene};
use crate::Renderer;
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

    /// What rays can hit, in both tops.
    pub(super) fn traced_objects(&self) -> u32 {
        match self.gpu {
            Some(_) if !self.refused() => (self.placed.len() + self.moving.placed.len()) as u32,
            _ => 0,
        }
    }

    #[cfg(test)]
    pub(crate) fn moving_count(&self) -> usize {
        self.moving.placed.len()
    }
}

impl Renderer {
    /// Those on `layers`, empty with `None`; refused, retried once they shrank and it all fits.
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
        self.place_movers(&mut tree, id, (scene, layers));
        self.retained.scene_mut(id)?.rays = tree;
        Some(())
    }

    /// `tree` is the scene's, taken out of it.
    fn place_movers(
        &mut self,
        tree: &mut RayTree,
        id: SceneId,
        (scene, layers): (&Scene, Option<u32>),
    ) -> Option<()> {
        let mut built = Rebuilt::default();
        let before = tree.moving.placed.len();
        for _ in 0..TRIES {
            let changed = match layers {
                Some(layers) => {
                    let mut ready = std::mem::take(&mut self.retained.ray_meshes);
                    let rs = self.retained.scene(id)?;
                    let resident = |h| self.traced_revision(rs, h);
                    let mut ahead = |h, rev| self.take_ready(&mut ready, (h, rev));
                    let sources = (&resident as _, &mut ahead as _);
                    let changed = tree.regather((rs, layers), scene, sources, &mut built);
                    self.retained.ray_meshes = ready;
                    changed
                }
                None => tree.clear_moving(),
            };
            let written = tree.gpu.as_ref().is_none_or(|g| g.moving_written);
            built.top |= u32::from(changed || (!written && !tree.refused()));
            if tree.refused() {
                let shrank = changed && tree.moving.placed.len() < before;
                if !shrank || tree.fits(&self.device, self.ray_path()).is_err() {
                    break;
                }
                tree.gpu = None;
                self.place_statics(tree, id, scene);
                continue;
            } else if written && !changed {
                break;
            } else if let Some(grown) = self.upload_rays(tree, Top::Movers, id) {
                self.frame_counters.ray_tree_growths += grown;
                break;
            }
            tree.start_over();
            self.place_statics(tree, id, scene);
        }
        self.frame_counters.ray_moving_rebuilds += built.top;
        self.frame_counters.ray_mesh_builds += built.meshes;
        Some(())
    }
}
