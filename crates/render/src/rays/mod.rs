//! Ray-traced geometry: a two-level tree walked in `rt/trace.wgsl`, or asked of the GPU
//! (`hardware`).

mod ahead;
pub mod bake;
mod bind;
pub(crate) mod build;
mod frame;
mod gpu;
pub(crate) mod hardware;
mod mesh;
mod moving;
mod place;
#[cfg(any(test, feature = "dev"))]
pub mod probe;
pub(crate) mod shade;
mod top;
mod upload;
#[cfg(any(test, feature = "dev"))]
pub(crate) mod walk;

use std::{collections::BTreeMap, sync::Arc};

use ahead::Ahead;
pub(crate) use ahead::{prebuild, Prebuilt};
pub(crate) use bind::layout;
#[cfg(test)]
pub(crate) use frame::limit_for_tests;
pub(crate) use frame::Taken;
pub(crate) use mesh::{face, MeshTree};
#[cfg(any(test, feature = "dev"))]
pub(crate) use top::Packed;

pub use hardware::Path;

use crate::scene::{MeshHandle, RayMeshes, RenderObject, RenderScene};
use crate::{gpu::ops::remade_if, gpu::ops::KeptList, Renderer};
use rusty_components::{mesh::MeshRevision, ShadowCasting};
use rusty_scene::{Scene, SceneId};
use top::Placed;

/// `rt::trace`'s bind group index.
pub const GROUP: u32 = 3;

/// Rebuilt after a static object's `touch` moved its placement or the active cameras'
/// layers change. A mesh's tree lives while its `GpuMesh` does, at its revision.
#[derive(Default)]
pub struct RayTree {
    meshes: BTreeMap<MeshHandle, (MeshRevision, Arc<MeshTree>)>,
    placed: Vec<Placed>,
    layers: Option<u32>,
    stale: bool,
    refused: Option<gpu::Refused>,
    gpu: Option<gpu::GpuTree>,
    /// Kept until released (`frame.rs`).
    held: bool,
    fallback_said: bool,
    generation: u64,
    moving: moving::Moving,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Rebuilt {
    pub top: u32,
    pub meshes: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Changed {
    Top,
    Geometry,
}

/// `None` once the mesh was released.
type Resident<'a> = &'a dyn Fn(MeshHandle) -> Option<MeshRevision>;

impl RayTree {
    pub(crate) fn touch(&mut self) {
        self.stale = true;
    }

    /// The meshes placed or on the GPU: as there until a mover brings one.
    #[cfg(any(test, feature = "dev"))]
    pub(crate) fn packed(&self) -> Packed {
        let used = self.used();
        let held = |h: &MeshHandle| self.gpu.as_ref().is_some_and(|g| g.roots.contains_key(h));
        let meshes = self
            .meshes
            .iter()
            .filter(|(h, _)| used.contains(h) || held(h));
        let meshes = meshes.map(|(&h, (_, t))| (h, &**t));
        top::pack(meshes, (&self.placed, &self.moving.placed), true).0
    }

    /// What a fresh build holds.
    #[cfg(test)]
    fn placed_only(&self) -> Packed {
        let placed = |h: &MeshHandle| self.placed.iter().any(|p| p.mesh == *h);
        let meshes = self.meshes.iter().filter(|(h, _)| placed(h));
        let meshes = meshes.map(|(&h, (_, t))| (h, &**t));
        top::pack(meshes, (&self.placed, &[]), true).0
    }

    #[cfg(any(test, feature = "dev"))]
    pub(crate) fn mesh_count(&self) -> u32 {
        self.meshes.len() as u32
    }

    /// 0 while refused.
    pub fn gpu_bytes(&self) -> u64 {
        match self.refused {
            Some(_) => 0,
            None => self.gpu.as_ref().map_or(0, gpu::GpuTree::bytes),
        }
    }

    pub(crate) fn generation(&self) -> u64 {
        self.generation
    }

    pub fn refused(&self) -> bool {
        self.refused.is_some()
    }

    pub fn bind_group(&self) -> Option<&wgpu::BindGroup> {
        self.gpu.as_ref().map(|g| &g.group)
    }

    pub fn path(&self) -> Option<Path> {
        self.gpu.as_ref().map(gpu::GpuTree::path)
    }

    fn rebuild(
        &mut self,
        rs: &RenderScene,
        scene: &Scene,
        (resident, ahead): (Resident, Ahead),
        built: &mut Rebuilt,
    ) -> Option<Changed> {
        let layers = camera_layers(scene);
        let before = self.meshes.len();
        self.meshes.retain(|&h, (rev, _)| resident(h) == Some(*rev));
        let mut geometry = self.meshes.len() != before;
        if !geometry && !self.stale && self.layers == Some(layers) {
            return None;
        }
        let mut placed = Vec::new();
        let shapes = &rs.ray_meshes;
        for (id, o) in rs.objects().filter(|(_, o)| traced(o, layers, shapes)) {
            let Some(p) = Placed::of(o, shapes) else {
                continue;
            };
            let source = (id, p.mesh, shapes);
            if let Some(fresh) = self.keep_mesh(source, scene, (resident, &mut *ahead)) {
                built.meshes += u32::from(fresh);
                geometry = true;
            }
            placed.push(p);
        }
        let same = placed == self.placed && self.layers == Some(layers);
        self.stale = false;
        if !geometry && same && self.gpu.is_some() {
            return None;
        }
        self.placed = placed;
        self.layers = Some(layers);
        self.stale = false;
        self.generation += 1;
        built.top += 1;
        Some(if geometry {
            Changed::Geometry
        } else {
            Changed::Top
        })
    }
}

fn traced(o: &RenderObject, layers: u32, shapes: &RayMeshes) -> bool {
    o.is_static && hit(o, layers, shapes)
}

/// Stand-ins on any layer.
fn hit(o: &RenderObject, layers: u32, shapes: &RayMeshes) -> bool {
    let still = o.resident && !o.palette && !o.moving;
    let drawn = o.shown && rusty_scene::layer_in_mask(o.layer, layers);
    let stands_in = o.active && o.cast == ShadowCasting::ShadowsOnly;
    (drawn || stands_in) && (still || shapes.of(o).is_some())
}

/// The records rays find lit.
pub(crate) fn lit_records(o: &RenderObject, layers: u32, shapes: &RayMeshes) -> Vec<u32> {
    let met = o.shown && traced(o, layers, shapes);
    if !met || shapes.of(o).is_some() || Placed::of(o, shapes).is_none() {
        return Vec::new();
    }
    let lit = o.slots.iter().filter(|s| s.key.traits.lit);
    let met = lit.filter(|s| mesh::slot_face(s) != face::SKIP);
    met.map(|s| s.key.record).collect()
}

/// What active cameras draw; every layer with none.
pub(crate) fn camera_layers(scene: &Scene) -> u32 {
    let world = &scene.world;
    let cameras = world.ids_with_camera().into_iter();
    let active = cameras.filter(|&id| world.is_active_in_hierarchy(id));
    let masks = active.filter_map(|id| {
        world
            .camera(id)
            .filter(|c| c.active)
            .map(|c| c.culling_mask)
    });
    masks.reduce(|a, b| a | b).unwrap_or(u32::MAX)
}

impl Renderer {
    /// `None` before its first extract.
    pub fn ray_tree(&mut self, scene: &Scene) -> Option<&RayTree> {
        self.refresh_rays(scene.id(), scene)?;
        self.retained.scene(scene.id()).map(|rs| &rs.rays)
    }

    fn traced_revision(&self, rs: &RenderScene, mesh: MeshHandle) -> Option<MeshRevision> {
        let shape = rs.ray_meshes.shape(mesh).map(|s| s.revision);
        shape.or_else(|| self.gpu_mesh_of(mesh).map(|g| g.revision))
    }

    fn refresh_rays(&mut self, id: SceneId, scene: &Scene) -> Option<()> {
        if self.retained.scene(id)?.rays.held {
            return Some(());
        }
        let mut tree = std::mem::take(&mut self.retained.scene_mut(id)?.rays);
        let mut built = Rebuilt::default();
        let mut prebuilt = std::mem::take(&mut self.retained.ray_meshes);
        let rs = self.retained.scene(id)?;
        let resident = |h| self.traced_revision(rs, h);
        let meshes = &self.retained.meshes;
        let mut ahead = |h, rev| prebuilt.remove(&(meshes.id(h).clone(), rev));
        let changed = tree.rebuild(rs, scene, (&resident, &mut ahead), &mut built);
        self.retained.ray_meshes = prebuilt;
        let same_path = tree.refused() || tree.path() == Some(self.ray_path());
        if changed.is_some() || !same_path || tree.gpu.is_none() {
            let top_only = changed == Some(Changed::Top) && same_path;
            self.upload_rays(&mut tree, top_only, id);
        }
        self.frame_counters.ray_tree_rebuilds += remade_if(built.top, KeptList::RayTree);
        self.frame_counters.ray_mesh_builds += built.meshes;
        self.retained.scene_mut(id)?.rays = tree;
        Some(())
    }

    #[cfg(test)]
    pub(crate) fn rays_kept_equal_fresh(&mut self, scene: &Scene) -> Result<(), String> {
        let kept = self.ray_tree(scene).ok_or("not extracted")?.placed_only();
        let rs = self.retained.scene(scene.id()).ok_or("not extracted")?;
        let mut fresh = RayTree::default();
        let resident = |h| self.traced_revision(rs, h);
        let ahead: Ahead = &mut |_, _| None;
        fresh.rebuild(rs, scene, (&resident, ahead), &mut Rebuilt::default());
        let fresh = fresh.packed();
        match kept == fresh {
            true => Ok(()),
            false => Err(format!(
                "the kept ray tree differs from a fresh one: {:?} vs {:?}",
                kept.instances, fresh.instances
            )),
        }
    }

    pub(crate) fn ray_tree_bytes(&self) -> u64 {
        self.retained.scenes().map(|rs| rs.rays.gpu_bytes()).sum()
    }

    pub(crate) fn ray_trees_in_hardware(&self) -> u32 {
        let paths = self.retained.scenes().filter_map(|rs| rs.rays.path());
        paths.filter(|&p| p == Path::Hardware).count() as u32
    }
}

#[cfg(all(test, feature = "dev"))]
mod dust2_gpu_tests;
#[cfg(test)]
mod fixtures;
#[cfg(test)]
mod frame_gpu_tests;
#[cfg(test)]
mod grow_gpu_tests;
#[cfg(test)]
mod kept_gpu_tests;
#[cfg(test)]
mod limit_gpu_tests;
#[cfg(test)]
mod moving_gpu_tests;
#[cfg(test)]
mod shadow_ray_gpu_tests;
#[cfg(test)]
mod stand_in_gpu_tests;
#[cfg(test)]
mod trace_gpu_tests;
#[cfg(test)]
mod walk_tests;
