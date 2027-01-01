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
#[cfg(any(test, feature = "dev"))]
mod packed;
#[cfg(any(test, feature = "dev"))]
pub mod probe;
pub(crate) mod shade;
mod top;
mod upload;
#[cfg(any(test, feature = "dev"))]
pub(crate) mod walk;

use std::collections::BTreeMap;

pub(crate) use ahead::{prebuild, Prebuilt};
use ahead::{Ahead, Kept};
pub(crate) use bind::layout;
#[cfg(test)]
pub(crate) use frame::limit_for_tests;
pub(crate) use frame::Taken;
pub(crate) use mesh::{face, MeshTree};
#[cfg(any(test, feature = "dev"))]
pub(crate) use packed::Packed;

pub use hardware::Path;

use crate::scene::{MeshHandle, RayMeshes, RenderObject, RenderScene};
use crate::{gpu::ops::remade, gpu::ops::KeptList, Renderer};
use hardware::Top;
use rusty_components::{mesh::MeshRevision, ShadowCasting};
use rusty_scene::{Scene, SceneId};
use top::Placed;

/// `rt::trace`'s bind group index.
pub const GROUP: u32 = 3;

/// Rebuilt after a static object's `touch` moved its placement or the active cameras'
/// layers change. A mesh is kept while its `GpuMesh` is, at its revision.
#[derive(Default)]
pub struct RayTree {
    meshes: BTreeMap<MeshHandle, Kept>,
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

/// The hardware fails, then the buffers are too full of holes.
const TRIES: usize = 3;

/// `None` once the mesh was released.
type Resident<'a> = &'a dyn Fn(MeshHandle) -> Option<MeshRevision>;

impl RayTree {
    pub(crate) fn touch(&mut self) {
        self.stale = true;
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
    ) -> bool {
        let layers = camera_layers(scene);
        let mut geometry = self.drop_released(resident);
        if !geometry && !self.stale && self.layers == Some(layers) {
            return false;
        }
        remade(KeptList::RayTree);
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
            return false;
        }
        self.placed = placed;
        self.layers = Some(layers);
        self.generation += 1;
        built.top = 1;
        true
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
    let met = o.shown && hit(o, layers, shapes);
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
        let nursery = self.retained.nursery.clone();
        let rs = self.retained.scene_mut(id)?;
        rs.want_plants(scene, &nursery);
        let mut tree = std::mem::take(&mut rs.rays);
        self.place_statics(&mut tree, id, scene);
        self.retained.scene_mut(id)?.rays = tree;
        Some(())
    }

    fn place_statics(&mut self, tree: &mut RayTree, id: SceneId, scene: &Scene) -> Option<()> {
        let mut ready = std::mem::take(&mut self.retained.ray_meshes);
        let mut built = Rebuilt::default();
        let rs = self.retained.scene(id)?;
        let resident = |h| self.traced_revision(rs, h);
        let mut ahead = |h, rev| self.take_ready(&mut ready, (h, rev));
        let mut grown = 0;
        for _ in 0..TRIES {
            if !tree.refused() && tree.path().is_some_and(|p| p != self.ray_path()) {
                tree.start_over();
            }
            let changed = tree.rebuild(rs, scene, (&resident, &mut ahead), &mut built);
            if !changed && tree.gpu.is_some() {
                break;
            }
            if let Some(growths) = self.upload_rays(tree, Top::Statics, id) {
                grown = growths;
                break;
            }
            tree.start_over();
        }
        self.retained.ray_meshes = ready;
        self.frame_counters.ray_tree_rebuilds += built.top;
        self.frame_counters.ray_mesh_builds += built.meshes;
        self.frame_counters.ray_tree_growths += grown;
        Some(())
    }

    #[cfg(test)]
    pub(crate) fn rays_kept_equal_fresh(&mut self, scene: &Scene) -> Result<(), String> {
        self.ray_tree(scene).ok_or("not extracted")?;
        let rs = self.retained.scene(scene.id()).ok_or("not extracted")?;
        let mut fresh = RayTree::default();
        let resident = |h| self.traced_revision(rs, h);
        let ahead: Ahead = &mut |_, _| None;
        fresh.rebuild(rs, scene, (&resident, ahead), &mut Rebuilt::default());
        let kept = &rs.rays;
        let same = |(h, new): (_, &Kept)| {
            let old = kept.meshes.get(h).map(|k| (k.revision, &k.extent));
            old == Some((new.revision, &new.extent))
        };
        match kept.placed == fresh.placed && fresh.meshes.iter().all(same) {
            true => Ok(()),
            false => Err(format!(
                "the kept ray tree differs from a fresh one: {:?} vs {:?}",
                kept.placed, fresh.placed
            )),
        }
    }

    pub(crate) fn ray_tree_bytes(&self) -> u64 {
        self.retained.scenes().map(|rs| rs.rays.gpu_bytes()).sum()
    }

    pub(crate) fn ray_traced_objects(&self) -> u32 {
        let scenes = self.retained.scenes();
        scenes.map(|rs| rs.rays.traced_objects()).sum()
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
