//! What the renderer hands the ray tree, [`rusty_rays`]: the scene's objects as a plain list, each
//! mesh's buffers when it joins, and what a hit is shaded with; and the tests that need a whole
//! renderer.

pub(crate) use rusty_rays::*;

mod ahead;
mod frame;
#[cfg(any(test, feature = "dev"))]
pub mod probe;
pub(crate) mod shade;

pub(crate) use ahead::{prebuild, Prebuilt};
#[cfg(test)]
pub(crate) use frame::limit_for_tests;

use crate::scene::{MeshHandle, RayMeshes, RenderObject, RenderScene, SlotDraw};
use crate::stats::RenderSwitch;
use crate::Renderer;
use ahead::source_tree;
use rusty_components::{mesh::MeshRevision, RenderFace, ShadowCasting};
use rusty_scene::{Scene, SceneId};

impl From<MeshHandle> for MeshKey {
    fn from(mesh: MeshHandle) -> Self {
        Self(mesh.0)
    }
}

impl From<MeshKey> for MeshHandle {
    fn from(mesh: MeshKey) -> Self {
        Self(mesh.0)
    }
}

fn slot_face(slot: &SlotDraw) -> u32 {
    if slot.transparent || slot.clip.is_some() {
        return face::SKIP;
    }
    let code = match slot.face {
        RenderFace::Front => face::FRONT,
        RenderFace::Back => face::BACK,
        RenderFace::Both => face::BOTH,
    };
    code | slot.key.record << face::RECORD_SHIFT
}

pub(crate) fn placed(object: &RenderObject, shapes: &RayMeshes) -> Option<Placed> {
    let (mesh, faces) = match shapes.of(object) {
        Some(shape) => (shape.mesh, vec![shape.face()]),
        None => (object.mesh, object.slots.iter().map(slot_face).collect()),
    };
    let traced = faces.iter().any(|&f| f != face::SKIP);
    let inverse = object.world.inverse();
    (traced && inverse.is_finite()).then_some(Placed {
        mesh: mesh.into(),
        world: object.world,
        slot: object.slot,
        faces,
        casts: object.cast.casts(),
        seen: object.shown,
    })
}

fn traced(o: &RenderObject, layers: u32, shapes: &RayMeshes) -> bool {
    o.is_static && hit(o, layers, shapes)
}

/// [`traced`], of a rigid object that is not static.
fn moving_traced(o: &RenderObject, layers: u32, shapes: &RayMeshes) -> bool {
    !o.is_static && hit(o, layers, shapes)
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
    if !met || shapes.of(o).is_some() || placed(o, shapes).is_none() {
        return Vec::new();
    }
    let lit = o.slots.iter().filter(|s| s.key.traits.lit);
    let met = lit.filter(|s| slot_face(s) != face::SKIP);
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

    fn ray_gpu(&self) -> RayGpu<'_> {
        RayGpu {
            device: &self.device,
            queue: &self.queue,
            support: &self.retained.ray_support,
            hardware: self.switches.on(RenderSwitch::HardwareRays),
        }
    }

    pub(crate) fn ray_path(&self) -> Path {
        self.ray_gpu().path()
    }

    fn traced_revision(&self, rs: &RenderScene, mesh: MeshHandle) -> Option<MeshRevision> {
        let shape = rs.ray_meshes.shape(mesh).map(|s| s.revision);
        shape.or_else(|| self.gpu_mesh_of(mesh).map(|g| g.revision))
    }

    fn refresh_rays(&mut self, id: SceneId, scene: &Scene) -> Option<()> {
        if self.retained.scene(id)?.rays.is_held() {
            return Some(());
        }
        let nursery = self.retained.nursery.clone();
        self.retained.scene_mut(id)?.want_plants(scene, &nursery);
        self.with_rays((id, scene), |tree, gpu, from, built| {
            tree.refresh(gpu, from, built)
        })
    }

    /// Those on `layers`, empty with `None`.
    fn refresh_moving(&mut self, id: SceneId, scene: &Scene, layers: Option<u32>) -> Option<()> {
        self.with_rays((id, scene), |tree, gpu, from, built| {
            tree.refresh_movers(gpu, (from, layers), built)
        })
    }

    /// `act` on the scene's tree, taken out of it.
    fn with_rays(
        &mut self,
        (id, scene): (SceneId, &Scene),
        act: impl FnOnce(&mut RayTree, RayGpu, &mut Objects, &mut Built),
    ) -> Option<()> {
        let mut tree = std::mem::take(&mut self.retained.scene_mut(id)?.rays);
        let mut ready = std::mem::take(&mut self.retained.ray_meshes);
        let mut built = Built::default();
        let rs = self.retained.scene(id)?;
        self.ray_objects((rs, scene), &mut ready, |from| {
            act(&mut tree, self.ray_gpu(), from, &mut built)
        });
        self.retained.ray_meshes = ready;
        self.retained.scene_mut(id)?.rays = tree;
        let c = &mut self.frame_counters;
        c.ray_tree_rebuilds += built.statics;
        c.ray_moving_rebuilds += built.movers;
        c.ray_mesh_builds += built.meshes;
        c.ray_tree_growths += built.growths;
        Some(())
    }

    fn ray_objects<R>(
        &self,
        (rs, scene): (&RenderScene, &Scene),
        ready: &mut Prebuilt,
        read: impl FnOnce(&mut Objects) -> R,
    ) -> R {
        let shapes = &rs.ray_meshes;
        let statics = |layers| {
            let traced = rs.objects().filter(|(_, o)| traced(o, layers, shapes));
            (traced.filter_map(|(id, o)| Some((id, placed(o, shapes)?)))).collect()
        };
        let movers = |layers| {
            let traced = (rs.dynamic_objects()).filter(|(_, o)| moving_traced(o, layers, shapes));
            let listed = |(id, o): (u32, &RenderObject)| {
                Some(((id, placed(o, shapes)?), o.centre(o.bounds)))
            };
            traced.filter_map(listed).collect()
        };
        read(&mut Objects {
            scene: scene.id(),
            layers: &|| camera_layers(scene),
            statics: &statics,
            movers: &movers,
            revision: &|mesh| self.traced_revision(rs, mesh.into()),
            build: &|id, mesh| source_tree((id, mesh.into(), shapes), scene),
            ahead: &mut |mesh, revision| self.take_ready(ready, (mesh.into(), revision)),
            trees: &|id| self.retained.scene(id).map(|rs| &rs.rays),
        })
    }

    /// `None` before its first extract.
    #[cfg(any(test, feature = "dev"))]
    pub(crate) fn packed_rays(&self, scene: &Scene) -> Option<Packed> {
        let rs = self.retained.scene(scene.id())?;
        let shapes = &rs.ray_meshes;
        let mut worn = std::collections::BTreeMap::new();
        for (id, o) in rs.objects() {
            let mesh = shapes.of(o).map_or(o.mesh, |shape| shape.mesh);
            worn.entry(mesh).or_insert(id);
        }
        Some(rs.rays.packed(|mesh| {
            let mesh = mesh.into();
            source_tree((*worn.get(&mesh)?, mesh, shapes), scene)
        }))
    }

    #[cfg(test)]
    pub(crate) fn rays_kept_equal_fresh(&mut self, scene: &Scene) -> Result<(), String> {
        self.ray_tree(scene).ok_or("not extracted")?;
        let rs = self.retained.scene(scene.id()).ok_or("not extracted")?;
        let none = &mut Prebuilt::default();
        let differs = self.ray_objects((rs, scene), none, |from| rs.rays.differs_from_fresh(from));
        differs.map_or(Ok(()), |how| {
            Err(format!("the kept ray tree differs from a fresh one: {how}"))
        })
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
mod frame_gpu_tests;
#[cfg(test)]
mod kept_gpu_tests;
#[cfg(test)]
mod moving_gpu_tests;
#[cfg(test)]
mod shadow_ray_gpu_tests;
#[cfg(test)]
mod stand_in_gpu_tests;
#[cfg(test)]
mod step;
