use glam::Vec3;

use super::{Kept, RayTree};
use crate::gpu::Gpu;
use crate::hardware::{Path, Support};
use crate::mesh::MeshTree;
use crate::top::Placed;
use crate::MeshKey;
use rusty_components::mesh::MeshRevision;
use rusty_scene::SceneId;

/// What a tree is uploaded with.
#[derive(Clone, Copy)]
pub struct RayGpu<'a> {
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    pub support: &'a Support,
    /// Whether the hardware may trace.
    pub hardware: bool,
}

impl<'a> RayGpu<'a> {
    pub fn path(&self) -> Path {
        self.support.path(self.device, self.hardware)
    }

    pub(crate) fn parts(&self) -> Gpu<'a> {
        (self.device, self.queue, self.support)
    }
}

/// With the caller's id of it.
pub type Listed = (u32, Placed);

/// What a tree reads of its scene, each asked only once something changed.
pub struct Objects<'a> {
    pub scene: SceneId,
    /// What its cameras draw.
    pub layers: &'a dyn Fn() -> u32,
    /// The still objects on those layers.
    pub statics: &'a dyn Fn(u32) -> Vec<Listed>,
    /// The rigid moving ones, and their centres.
    pub movers: &'a dyn Fn(u32) -> Vec<(Listed, Vec3)>,
    /// `None` once the mesh was released.
    pub revision: &'a dyn Fn(MeshKey) -> Option<MeshRevision>,
    /// A mesh's tree, from the buffers of an object that wears it.
    pub build: &'a dyn Fn(u32, MeshKey) -> Option<MeshTree>,
    /// One already at hand.
    pub ahead: &'a mut dyn FnMut(MeshKey, MeshRevision) -> Option<Kept>,
    /// The trees a [`Kept::copied`] copies from.
    pub trees: &'a dyn Fn(SceneId) -> Option<&'a RayTree>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Built {
    pub statics: u32,
    pub movers: u32,
    pub meshes: u32,
    pub growths: u32,
}
