//! The moving objects' top: a second, small top over the shared mesh trees, walked after
//! the static one, regathered on a frame one moved and written in place (`gpu/place.rs`), so
//! the static top is never rebuilt or uploaded again for it.

use rusty_gpu::ops::{remade, KeptList};
use std::collections::BTreeSet;

use glam::Vec3;

use super::{Built, Objects, RayGpu, TRIES};
use crate::hardware::Top;
use crate::top::Placed;
use crate::{MeshKey, RayTree};

#[derive(Default)]
pub(crate) struct Moving {
    pub placed: Vec<Placed>,
    /// Slots and centres of those a hit shades, for the probe blends.
    pub centres: Vec<(u32, Vec3)>,
    fresh: bool,
    layers: Option<u32>,
    generation: u64,
}

impl RayTree {
    pub fn touch_moving(&mut self) {
        self.moving.fresh = false;
    }

    pub fn moving_generation(&self) -> u64 {
        self.moving.generation
    }

    pub fn moving_centres(&self) -> &[(u32, Vec3)] {
        &self.moving.centres
    }

    pub fn moving_bind_group(&self) -> Option<&wgpu::BindGroup> {
        self.gpu.as_ref().map(|g| &g.moving_group)
    }

    /// The moving top brought up to date, unless a frame holds the tree: the objects on `layers`,
    /// empty with `None`; refused, retried once they shrank and it all fits.
    pub fn refresh_movers(
        &mut self,
        gpu: RayGpu,
        (from, layers): (&mut Objects, Option<u32>),
        built: &mut Built,
    ) {
        if self.held {
            return;
        }
        let mut top = false;
        let before = self.moving.placed.len();
        for _ in 0..TRIES {
            let changed = match layers {
                Some(layers) => self.regather(layers, from, built),
                None => self.clear_moving(),
            };
            let written = self.gpu.as_ref().is_none_or(|g| g.moving_written);
            top |= changed || (!written && !self.refused());
            if self.refused() {
                let shrank = changed && self.moving.placed.len() < before;
                if !shrank || self.fits(gpu.device, gpu.path()).is_err() {
                    break;
                }
                self.gpu = None;
                self.place_statics(gpu, from, built);
                continue;
            } else if written && !changed {
                break;
            } else if let Some(grown) = self.upload(gpu, Top::Movers, from) {
                built.growths += grown;
                break;
            }
            self.start_over();
            self.place_statics(gpu, from, built);
        }
        built.movers += u32::from(top);
    }

    /// Whether the moving objects on `layers` changed.
    fn regather(&mut self, layers: u32, from: &mut Objects, built: &mut Built) -> bool {
        if self.moving.fresh && self.moving.layers == Some(layers) {
            return false;
        }
        remade(KeptList::RayMovingTree);
        let (mut placed, mut centres, mut geometry) = (Vec::new(), Vec::new(), false);
        for ((id, p), centre) in (from.movers)(layers) {
            if let Some(fresh) = self.keep_mesh((id, p.mesh), from) {
                built.meshes += u32::from(fresh);
                geometry = true;
            }
            if p.seen {
                centres.push((p.slot, centre));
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

    pub(crate) fn used(&self) -> BTreeSet<MeshKey> {
        let placed = self.placed.iter().chain(&self.moving.placed);
        placed.map(|p| p.mesh).collect()
    }

    /// What rays can hit, in both tops.
    pub fn traced_objects(&self) -> u32 {
        match self.gpu {
            Some(_) if !self.refused() => (self.placed.len() + self.moving.placed.len()) as u32,
            _ => 0,
        }
    }

    /// A test hook.
    #[doc(hidden)]
    pub fn moving_count(&self) -> usize {
        self.moving.placed.len()
    }
}
