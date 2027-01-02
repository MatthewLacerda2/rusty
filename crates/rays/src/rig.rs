//! Scenes' trees kept alone, with no renderer: a device, and a plain list of the opaque objects.

use std::collections::BTreeMap;

use glam::Vec3;

use crate::fixtures::{rays, Fixture};
use crate::hardware::{BOUND, FEATURE};
use crate::walk::Hit;
use crate::{face, MeshKey, MeshTree, Objects, Packed, Path, Placed};
use crate::{Built, RayGpu, RayTree, Support, Taken};
use rusty_components::mesh::MeshRevision;
use rusty_components::{RenderFace, RenderMode};
use rusty_gpu::test_gpu::{device_asking_or_skip, Gpu};
use rusty_scene::{MeshComponent, Scene, SceneId};

pub(crate) type Rays = Vec<(Vec3, Vec3, f32)>;

/// Whether it is still, and its centre.
type Solid = ((u32, Placed), bool, Vec3);

#[derive(Default)]
struct Kept {
    tree: RayTree,
    solids: Vec<Solid>,
}

pub(crate) struct Rig {
    /// Since last cleared.
    pub(crate) built: Built,
    pub(crate) support: Support,
    hardware: bool,
    scenes: BTreeMap<SceneId, Kept>,
    names: BTreeMap<String, MeshKey>,
    /// Each until [`Rig::release`].
    meshes: BTreeMap<MeshKey, MeshRevision>,
    // Declared last: its slot frees after everything made from it.
    pub(crate) gpu: Gpu,
}

fn named(mesh: &MeshComponent) -> String {
    format!("{} {:?}", mesh.primitive_type, mesh.own_geometry)
}

fn tree_of(mesh: &MeshComponent) -> MeshTree {
    MeshTree::build(&mesh.vertices, &mesh.indices, mesh.index_ranges())
}

/// Each run's word; see-through ones are passed.
fn faces(scene: &Scene, id: u32, runs: usize) -> Vec<u32> {
    let worn = scene.world.material(id).map(|m| m.materials.clone());
    let worn = worn.unwrap_or_default();
    let word = |run: usize| {
        let name = worn.get(run).or(worn.last());
        let Some(m) = name.and_then(|name| scene.materials.get(name)) else {
            return face::FRONT;
        };
        match (m.render_mode, m.render_face) {
            (RenderMode::Transparent, _) => face::SKIP,
            (_, RenderFace::Front) => face::FRONT,
            (_, RenderFace::Back) => face::BACK,
            (_, RenderFace::Both) => face::BOTH,
        }
    };
    (0..runs).map(word).collect()
}

impl Rig {
    pub(crate) fn or_skip() -> Option<Self> {
        let gpu = device_asking_or_skip(|adapter| {
            let traces = adapter.features() & FEATURE;
            let mut limits = wgpu::Limits {
                max_storage_buffers_per_shader_stage: 16,
                ..Default::default()
            };
            if !traces.is_empty() {
                limits = limits.using_minimum_supported_acceleration_structure_values();
                limits.max_acceleration_structures_per_shader_stage = BOUND;
            }
            wgpu::DeviceDescriptor {
                required_features: traces,
                required_limits: limits,
                // SAFETY: the token accepts that wgpu's ray queries may hold bugs of their own.
                experimental_features: unsafe { wgpu::ExperimentalFeatures::enabled() },
                ..Default::default()
            }
        })?;
        Some(Self {
            built: Built::default(),
            support: Support::default(),
            hardware: true,
            scenes: BTreeMap::new(),
            names: BTreeMap::new(),
            meshes: BTreeMap::new(),
            gpu,
        })
    }

    pub(crate) fn hardware() -> Option<Self> {
        let mut rig = Self::or_skip()?;
        rig.trace_through(Path::Hardware).then_some(rig)
    }

    pub(crate) fn on_each_path(test: impl Fn(&mut Self)) {
        for path in [Path::Shader, Path::Hardware] {
            let Some(mut rig) = Self::or_skip() else {
                return;
            };
            if rig.trace_through(path) {
                test(&mut rig);
            }
        }
    }

    /// `false` where this adapter has no ray queries to trace through.
    pub(crate) fn trace_through(&mut self, path: Path) -> bool {
        self.hardware = path == Path::Hardware;
        let taken = self.path() == path;
        if !taken {
            eprintln!("[rays] skipped: this adapter has no ray queries");
        }
        taken
    }

    pub(crate) fn path(&self) -> Path {
        self.support.path(&self.gpu.device, self.hardware)
    }

    pub(crate) fn slot(id: u32) -> u32 {
        id + 1
    }

    /// Lists `scene`'s objects, and touches its tree if they changed.
    pub(crate) fn extract_scene(&mut self, scene: &Scene) {
        let mut solids = Vec::new();
        for id in scene.world.ids_with_mesh() {
            let mesh = scene.world.mesh(id).expect("it has one");
            let next = MeshKey(self.names.len() as u32);
            let key = *self.names.entry(named(&mesh)).or_insert(next);
            self.meshes.insert(key, mesh.revision);
            let world = scene.world.local_to_world(id);
            let placed = Placed {
                mesh: key,
                world,
                slot: Self::slot(id),
                faces: faces(scene, id, mesh.index_ranges().count()),
                casts: true,
                seen: true,
            };
            let traced = placed.faces.iter().any(|&f| f != face::SKIP);
            if traced && scene.world.is_active_in_hierarchy(id) {
                let still = scene.world.is_static(id);
                let centre = world.transform_point3(Vec3::ZERO);
                solids.push(((id, placed), still, centre));
            }
        }
        let kept = self.scenes.entry(scene.id()).or_default();
        if kept.solids != solids {
            kept.solids = solids;
            kept.tree.touch();
            kept.tree.touch_moving();
        }
    }

    pub(crate) fn release(&mut self, mesh: &MeshComponent) {
        if let Some(key) = self.names.get(&named(mesh)) {
            self.meshes.remove(key);
        }
    }

    pub(crate) fn tree(&self, scene: &Scene) -> &RayTree {
        &self.scenes.get(&scene.id()).expect("extracted").tree
    }

    pub(crate) fn tree_mut(&mut self, scene: &Scene) -> &mut RayTree {
        &mut self.scenes.get_mut(&scene.id()).expect("extracted").tree
    }

    fn with_tree(&mut self, scene: &Scene, act: impl FnOnce(&mut RayTree, RayGpu, &mut Objects)) {
        let Kept { mut tree, solids } = self.scenes.remove(&scene.id()).expect("extracted");
        let of = |still: bool| solids.iter().filter(move |s| s.1 == still).cloned();
        let gpu = RayGpu {
            device: &self.gpu.device,
            queue: &self.gpu.queue,
            support: &self.support,
            hardware: self.hardware,
        };
        let mut from = Objects {
            scene: scene.id(),
            layers: &|| u32::MAX,
            statics: &|_| of(true).map(|s| s.0).collect(),
            movers: &|_| {
                of(false)
                    .map(|(listed, _, centre)| (listed, centre))
                    .collect()
            },
            revision: &|mesh| self.meshes.get(&mesh).copied(),
            build: &|id, _| Some(tree_of(&*scene.world.mesh(id)?)),
            ahead: &mut |_, _| None,
            trees: &|id| Some(&self.scenes.get(&id)?.tree),
        };
        act(&mut tree, gpu, &mut from);
        self.scenes.insert(scene.id(), Kept { tree, solids });
    }

    pub(crate) fn ray_tree(&mut self, scene: &Scene) -> &RayTree {
        let mut built = self.built;
        self.with_tree(scene, |tree, gpu, from| tree.refresh(gpu, from, &mut built));
        self.built = built;
        self.tree(scene)
    }

    /// Let go of at once.
    pub(crate) fn take_rays(&mut self, scene: &Scene, layers: Option<u32>) -> Option<Taken> {
        let mut built = self.built;
        self.with_tree(scene, |tree, gpu, from| {
            for _ in 0..2 {
                tree.refresh(gpu, from, &mut built);
                tree.refresh_movers(gpu, (from, layers), &mut built);
                if tree.compact(gpu) {
                    break;
                }
            }
        });
        self.built = built;
        let taken = self.tree_mut(scene).take(scene.id(), layers.is_some());
        self.tree_mut(scene).release();
        taken
    }

    pub(crate) fn packed_rays(&self, scene: &Scene) -> Packed {
        let kept = &self.scenes[&scene.id()];
        kept.tree.packed(|mesh| {
            let worn = kept.solids.iter().find(|s| s.0 .1.mesh == mesh)?;
            Some(tree_of(&*scene.world.mesh(worn.0 .0)?))
        })
    }

    pub(crate) fn trace(
        &mut self,
        scene: &Scene,
        rays: &[(Vec3, Vec3, f32)],
        moving: bool,
    ) -> Vec<(Option<Hit>, bool)> {
        if moving {
            self.take_rays(scene, Some(u32::MAX));
        }
        self.ray_tree(scene);
        let tree = &self.scenes[&scene.id()].tree;
        let gpu = (&self.gpu.device, &self.gpu.queue);
        crate::probe::trace(gpu, &self.support, (tree, moving), rays)
    }

    pub(crate) fn drop_rays(&mut self, scene: &Scene) {
        self.scenes.remove(&scene.id());
    }

    pub(crate) fn in_hardware(&self) -> usize {
        let paths = self.scenes.values().filter_map(|kept| kept.tree.path());
        paths.filter(|&p| p == Path::Hardware).count()
    }

    pub(crate) fn wait(&self) {
        let done = self.gpu.device.poll(wgpu::PollType::wait_indefinitely());
        done.expect("the GPU finishes");
    }
}

/// `n` seeded rays from inside the box from `lo` to `hi`.
pub(crate) fn eyes((lo, hi): (Vec3, Vec3), n: usize) -> Rays {
    let mut eyes = Fixture::one(0, glam::Mat4::IDENTITY);
    eyes.eyes = (lo, hi);
    rays(&eyes, n)
}
