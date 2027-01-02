//! A scene's tree: its static top here, its movers' (`moving`), its meshes (`kept`) and how they
//! reach the GPU (`upload`).

mod hooks;
mod kept;
mod moving;
mod objects;
mod take;
mod upload;

pub use kept::Kept;
pub(crate) use kept::Where;
pub use objects::{Built, Objects, RayGpu};
pub use take::Taken;

use std::collections::BTreeMap;

use crate::gpu::{GpuTree, Refused};
use crate::hardware::{Path, Top};
use crate::top::Placed;
use crate::MeshKey;
use moving::Moving;
use rusty_gpu::ops::{remade, KeptList};

/// Rebuilt after a static object's `touch` moved its placement or the cameras' layers change.
#[derive(Default)]
pub struct RayTree {
    pub(crate) meshes: BTreeMap<MeshKey, Kept>,
    pub(crate) placed: Vec<Placed>,
    layers: Option<u32>,
    stale: bool,
    pub(crate) refused: Option<Refused>,
    pub(crate) gpu: Option<GpuTree>,
    /// Kept until released (`take.rs`).
    pub(crate) held: bool,
    pub(crate) fallback_said: bool,
    generation: u64,
    pub(crate) moving: Moving,
}

/// The hardware fails, then the buffers are too full of holes.
const TRIES: usize = 3;

impl RayTree {
    pub fn touch(&mut self) {
        self.stale = true;
    }

    pub fn mesh_count(&self) -> u32 {
        self.meshes.len() as u32
    }

    /// 0 while refused.
    pub fn gpu_bytes(&self) -> u64 {
        match self.refused {
            Some(_) => 0,
            None => self.gpu.as_ref().map_or(0, GpuTree::bytes),
        }
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn refused(&self) -> bool {
        self.refused.is_some()
    }

    pub fn bind_group(&self) -> Option<&wgpu::BindGroup> {
        self.gpu.as_ref().map(|g| &g.group)
    }

    pub fn path(&self) -> Option<Path> {
        self.gpu.as_ref().map(GpuTree::path)
    }

    /// The static top, unless a frame holds the tree.
    pub fn refresh(&mut self, gpu: RayGpu, from: &mut Objects, built: &mut Built) {
        if !self.held {
            self.place_statics(gpu, from, built);
        }
    }

    pub(crate) fn place_statics(&mut self, gpu: RayGpu, from: &mut Objects, built: &mut Built) {
        let mut top = 0;
        for _ in 0..TRIES {
            if !self.refused() && self.path().is_some_and(|p| p != gpu.path()) {
                self.start_over();
            }
            let changed = self.rebuild(from, built);
            top |= u32::from(changed);
            if !changed && self.gpu.is_some() {
                break;
            }
            if let Some(growths) = self.upload(gpu, Top::Statics, from) {
                built.growths += growths;
                break;
            }
            self.start_over();
        }
        built.statics += top;
    }

    fn rebuild(&mut self, from: &mut Objects, built: &mut Built) -> bool {
        let layers = (from.layers)();
        let mut geometry = self.drop_released(from.revision);
        if !geometry && !self.stale && self.layers == Some(layers) {
            return false;
        }
        remade(KeptList::RayTree);
        let mut placed = Vec::new();
        for (id, p) in (from.statics)(layers) {
            if let Some(fresh) = self.keep_mesh((id, p.mesh), from) {
                built.meshes += u32::from(fresh);
                geometry = true;
            }
            placed.push(p);
        }
        let same = placed == self.placed && self.layers == Some(layers);
        self.stale = false;
        if !geometry && same && self.gpu.is_some() {
            return false;
        }
        self.placed = placed;
        self.layers = Some(layers);
        self.generation += 1;
        true
    }
}
