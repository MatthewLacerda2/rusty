mod casters;
mod classes;
#[cfg(test)]
mod classes_gpu_tests;
mod cull;
#[cfg(all(test, feature = "dev"))]
mod density_record_gpu_tests;
mod draw;
#[cfg(test)]
mod equivalence_ops;
#[cfg(test)]
mod equivalence_tests;
mod extract;
#[cfg(test)]
mod fixture;
#[cfg(test)]
mod gpu_tests;
mod handles;
#[cfg(test)]
mod idle_tests;
mod inputs;
#[cfg(test)]
mod interpolate_gpu_tests;
#[cfg(test)]
mod library_gpu_tests;
#[cfg(test)]
mod lightmaps_gpu_tests;
mod object;
mod occlusion;
#[cfg(test)]
mod priority_gpu_tests;
mod ray_meshes;
pub(crate) mod records;
#[cfg(test)]
mod records_gpu_tests;
pub(crate) mod residency;
#[cfg(test)]
mod shadow_ops;
#[cfg(test)]
mod stack_blend_gpu_tests;
#[cfg(test)]
mod stack_gpu_tests;
mod statics;
mod table;

use std::collections::{BTreeMap, BTreeSet};

pub(crate) use casters::{CasterIndex, Casts, Near, FEW};
pub(crate) use draw::{settle_debris, CameraSolids};
#[cfg(test)]
pub(crate) use fixture::frame as fixture_frame;
pub(crate) use handles::{MeshHandle, MeshHandles};
pub(crate) use object::{RenderObject, SlotDraw};
#[cfg(test)]
pub(crate) use occlusion::fixture as occlusion_fixture;
pub(crate) use occlusion::{OcclusionBinding, Rows};
pub(crate) use ray_meshes::{mesh_id as ray_mesh_id, RayMesh, RayMeshes, Shape as RayShape};
pub(crate) use records::{MaterialRecords, Variant};
pub(crate) use statics::{Poses, Seen, StaticRun, StaticRuns};
pub(crate) use table::{ObjectTable, SlotTable, Slotted};

use crate::passes::shadows::UnbakedCasters;
use crate::{GpuMesh, Renderer};
use rusty_scene::{Scene, SceneId};

/// Scenes kept at once (the main one, a preview tab, a capture's); past it the least recently drawn
/// goes.
const MAX_SCENES: usize = 4;

#[derive(Default)]
pub(crate) struct Retained {
    pub meshes: MeshHandles,
    pub objects: ObjectTable,
    pub records: MaterialRecords,
    inputs: u64,
    pub render_textures: u64,
    scenes: Vec<(SceneId, RenderScene)>,
    pub residency: residency::Residency,
    pub ray_support: crate::rays::hardware::Support,
    /// Mesh trees a load's warm-up built, taken by the first tree that places them.
    pub ray_meshes: crate::rays::Prebuilt,
    pub spare_targets: crate::render_texture::Spares,
}

impl Retained {
    pub(crate) fn touch(&mut self) {
        self.inputs += 1;
    }

    /// Moves with every [`Self::touch`].
    pub(crate) fn inputs(&self) -> u64 {
        self.inputs
    }

    fn take(&mut self, id: SceneId) -> RenderScene {
        match self.scenes.iter().position(|(s, _)| *s == id) {
            Some(at) => self.scenes.remove(at).1,
            None => RenderScene::default(),
        }
    }

    fn put(&mut self, id: SceneId, scene: RenderScene) -> Option<SceneId> {
        self.scenes.push((id, scene));
        let gone = (self.scenes.len() > MAX_SCENES).then(|| self.scenes[0].0)?;
        self.drop_scene(gone);
        Some(gone)
    }

    fn drop_scene(&mut self, id: SceneId) -> bool {
        let at = self.scenes.iter().position(|(s, _)| *s == id);
        let Some(at) = at else { return false };
        self.scenes.remove(at).1.release(&mut self.objects);
        self.records.release_scene(id);
        true
    }

    #[cfg(test)]
    pub(crate) fn kept_objects(&self) -> usize {
        self.scenes.iter().map(|(_, s)| s.objects.len()).sum()
    }

    pub(crate) fn scene(&self, id: SceneId) -> Option<&RenderScene> {
        self.scenes.iter().find(|(s, _)| *s == id).map(|(_, r)| r)
    }

    pub(crate) fn scene_mut(&mut self, id: SceneId) -> Option<&mut RenderScene> {
        let mut scenes = self.scenes.iter_mut();
        scenes.find(|(s, _)| *s == id).map(|(_, r)| r)
    }

    pub(crate) fn scenes(&self) -> impl Iterator<Item = &RenderScene> {
        self.scenes.iter().map(|(_, r)| r)
    }

    pub(crate) fn scenes_by_id(&self) -> impl Iterator<Item = (SceneId, &RenderScene)> {
        self.scenes.iter().map(|(id, r)| (*id, r))
    }

    pub(crate) fn scenes_mut(&mut self) -> impl Iterator<Item = &mut RenderScene> {
        self.scenes.iter_mut().map(|(_, r)| r)
    }

    /// Each kept scene's library materials whose normal map is `map`.
    fn wearing_normal(&self, map: &str) -> Vec<(SceneId, String, rusty_components::MaterialAsset)> {
        let scenes = self.scenes.iter();
        let libraries = scenes.filter_map(|(id, rs)| Some((*id, rs.inputs.as_ref()?.library())));
        let worn = libraries.flat_map(|(id, library)| {
            let wears = |m: &rusty_components::MaterialAsset| {
                m.normal_map.as_ref().is_some_and(|n| n.as_str() == map)
            };
            let named = library.iter().filter(move |(_, m)| wears(m));
            named.map(move |(name, m)| (id, name.clone(), m.clone()))
        });
        worn.collect()
    }
}

impl Renderer {
    /// A normal map's re-made upload moves its variance table: its records follow.
    pub(crate) fn rewrite_records_wearing(&mut self, map: &str) {
        for (id, name, asset) in self.retained.wearing_normal(map) {
            for (variant, slot) in self.retained.records.variants_of(id, &name) {
                let record = self.variant_record(variant, Some(&asset));
                self.retained.records.write(slot, record);
            }
        }
    }
}

#[derive(Default)]
pub(crate) struct RenderScene {
    inputs: Option<inputs::Inputs>,
    objects: BTreeMap<u32, RenderObject>,
    /// Ids by insertion sequence: `ids_with_mesh`'s order.
    order: BTreeMap<u64, u32>,
    by_material: BTreeMap<String, BTreeSet<u32>>,
    pub(crate) unbaked: UnbakedCasters,
    pub(crate) lod_groups: crate::lod::Groups,
    casting: Option<u64>,
    pub(crate) occlusion: OcclusionBinding,
    casters: casters::Gathering,
    statics: statics::Statics,
    library_meshes: Vec<String>,
    pub(crate) rays: crate::rays::RayTree,
    pub(crate) ray_meshes: RayMeshes,
    /// The objects that are not static: the moving ray top's candidates.
    dynamic: BTreeSet<u32>,
}

impl RenderScene {
    /// The objects in `ids_with_mesh` order, with their ids.
    pub(crate) fn objects(&self) -> impl Iterator<Item = (u32, &RenderObject)> {
        self.order.values().map(|&id| (id, &self.objects[&id]))
    }

    pub(crate) fn object(&self, id: u32) -> Option<&RenderObject> {
        self.objects.get(&id)
    }

    /// The objects that are not static, by id.
    pub(crate) fn dynamic_objects(&self) -> impl Iterator<Item = (u32, &RenderObject)> {
        self.dynamic.iter().map(|&id| (id, &self.objects[&id]))
    }

    fn take_departed(&mut self, scene: &Scene, ids: &[u32]) -> Vec<(u32, RenderObject)> {
        let departed = ids.iter().filter(|&&id| !scene.world.contains(id));
        let departed = departed.filter_map(|&id| {
            let object = self.objects.get(&id).filter(|o| !o.palette)?.clone();
            self.set(id, None);
            Some((id, object))
        });
        departed.collect()
    }

    fn set(&mut self, id: u32, object: Option<RenderObject>) {
        let old = self.objects.remove(&id);
        let dynamic = |o: &Option<RenderObject>| o.as_ref().is_some_and(|o| !o.is_static);
        if dynamic(&old) || dynamic(&object) {
            self.rays.touch_moving();
        }
        match dynamic(&object) {
            true => self.dynamic.insert(id),
            false => self.dynamic.remove(&id),
        };
        self.casters.count(old.as_ref(), object.as_ref());
        self.ray_meshes.count(old.as_ref(), object.as_ref());
        if let Some(old) = old {
            self.order.remove(&old.seq);
            self.forget_casting(id, &old);
            for name in &old.materials {
                let users = self.by_material.get_mut(name).expect("indexed with it");
                users.remove(&id);
                if users.is_empty() {
                    self.by_material.remove(name);
                }
            }
        }
        if let Some(object) = object {
            self.forget_casting(id, &object);
            self.order.insert(object.seq, id);
            for name in &object.materials {
                self.by_material.entry(name.clone()).or_default().insert(id);
            }
            self.objects.insert(id, object);
        }
        self.casters.set(id, self.objects.get(&id));
    }

    fn users_of<'a>(&'a self, names: &'a BTreeSet<String>) -> impl Iterator<Item = u32> + 'a {
        names
            .iter()
            .filter_map(|name| self.by_material.get(name))
            .flatten()
            .copied()
    }

    pub(crate) fn users_of_name<'a>(&'a self, name: &str) -> impl Iterator<Item = u32> + 'a {
        self.by_material.get(name).into_iter().flatten().copied()
    }

    pub(super) fn release(&mut self, table: &mut ObjectTable) {
        for object in self.objects.values() {
            table.release(object.slot);
        }
        self.objects.clear();
        self.dynamic.clear();
        self.order.clear();
        self.by_material.clear();
        self.casting = None;
        self.occlusion.forget();
        self.casters = casters::Gathering::default();
        self.statics = statics::Statics::default();
        self.rays = crate::rays::RayTree::default();
        self.ray_meshes = RayMeshes::default();
    }

    fn forget_casting(&mut self, id: u32, object: &RenderObject) {
        if object.is_static {
            self.casting = None;
            self.statics.touch(id, object.slot);
            self.occlusion.touch(id);
            self.casters.touch(id);
            self.rays.touch();
        }
    }

    fn regroup(&mut self, scene: &Scene, unbaked: UnbakedCasters) {
        self.occlusion.regroup(scene);
        if unbaked != self.unbaked {
            self.unbaked = unbaked;
            self.casting = None;
            self.casters.stale();
        }
    }
}

impl Renderer {
    pub(crate) fn gpu_mesh_of(&self, handle: MeshHandle) -> Option<&GpuMesh> {
        self.gpu_meshes.get(self.retained.meshes.id(handle))
    }
}
