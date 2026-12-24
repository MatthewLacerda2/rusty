use glam::{Mat3, Mat4, Vec3};

use super::{Ground, Sowing};
use crate::draw::batch::{BatchKey, DrawBatch};
use crate::draw::uniforms::{probe_occlusion_at, probe_sh_at};
use crate::gpu::draw_buffers::JointMatrix;
use crate::gpu::uniforms::ObjectData;
use crate::lod::{packed_motion, packed_proxy, LodSelection};
use crate::motion::MotionHistory;
use crate::passes::shadows::moves;
use crate::scene::MeshHandle;
use crate::{Frustum, InstanceData, Renderer};
use rusty_components::GrassRendererComponent;
use rusty_scene::{Camera, Scene};

/// A batch a cell; its `instances` are clumps.
#[derive(Default)]
pub(crate) struct GrassDraws {
    pub batches: Vec<DrawBatch>,
    /// By batch: what its clumps all draw with.
    pub shared: Vec<InstanceData>,
    pub group: Option<wgpu::BindGroup>,
    pub moves: bool,
}

impl GrassDraws {
    /// Each batch with the draw group it binds; none before the camera's upload.
    pub(crate) fn bound(&self) -> impl Iterator<Item = (&DrawBatch, &wgpu::BindGroup)> {
        let group = self.group.iter();
        group.flat_map(|g| self.batches.iter().map(move |b| (b, g)))
    }

    pub(crate) fn clumps(&self) -> u32 {
        self.batches.iter().map(|b| b.instances.len() as u32).sum()
    }
}

pub(crate) type GrassView<'a> = (&'a Camera, &'a Frustum, &'a LodSelection);

struct Placed {
    world: Mat4,
    motion: u32,
}

impl Renderer {
    /// Call after the camera's solids are gathered, before they are uploaded.
    pub(crate) fn grass_draws(
        &mut self,
        scene: &Scene,
        view: GrassView,
        history: Option<&MotionHistory>,
        joints: &mut Vec<JointMatrix>,
    ) -> GrassDraws {
        let mut draws = GrassDraws::default();
        // What a bake lights would keep the shape of one seed.
        if self.capture.static_only {
            return draws;
        }
        for id in scene.world.ids_with_grass_renderer() {
            let Some(grass) = scene.world.grass_renderer(id).map(|g| g.sanitized()) else {
                continue;
            };
            let Some((world, mesh)) = self.grown_ground(scene, id, view) else {
                continue;
            };
            let Some(key) = self.clump_key(scene, &grass) else {
                continue;
            };
            let mut placed = Placed { world, motion: 0 };
            let last = history.and_then(|h| h.pose(id)).map(|p| p.model);
            if let Some(last) = last.filter(|&last| last != world) {
                let from = Mat4::from_translation(world.w_axis.truncate());
                joints.push((last * world.inverse() * from).to_cols_array());
                placed.motion = joints.len() as u32;
            }
            draws.moves |= moves(&self.surface_shaders, key.pipeline);
            self.push_field(scene, (id, &grass, mesh), (placed, key, view), &mut draws);
        }
        draws
    }

    fn grown_ground(
        &self,
        scene: &Scene,
        id: u32,
        (cam, _, lod): GrassView,
    ) -> Option<(Mat4, MeshHandle)> {
        let ground = self.retained.scene(scene.id())?.object(id)?;
        let drawn = self.camera_draws(ground, cam.culling_mask) && !lod.hides(id);
        (drawn && !ground.palette && ground.world.is_finite())
            .then_some((ground.world, ground.mesh))
    }

    fn push_field(
        &mut self,
        scene: &Scene,
        (id, grass, mesh): (u32, &GrassRendererComponent, MeshHandle),
        (placed, key, (cam, frustum, lod)): (Placed, BatchKey, GrassView),
        draws: &mut GrassDraws,
    ) {
        let Some(ground) = scene.world.mesh(id) else {
            return;
        };
        let sowing = Sowing::of(grass);
        let from = Ground {
            mesh,
            revision: ground.revision,
            turned: Mat3::from_mat4(placed.world),
            max_slope: grass.max_slope,
        };
        let around = self.clump_reach(scene, grass, key.mesh) * sowing.largest();
        let mask = self.grass.masks.of(grass);
        let field = (scene.id(), id);
        self.grass.field(field, &ground, (from, (sowing, mask)));
        let origin = placed.world.w_axis.truncate();
        let eye = cam.position - origin;
        let gpu = (&self.device, &self.queue);
        let near = self.grass.grow(gpu, field, (eye, grass.draw_distance));
        let cells = &self.grass.fields[&field].cells;
        let near = near.iter().filter_map(|at| cells.get(at));
        for cell in near.filter(|c| !c.clumps.is_empty()) {
            let (low, high) = (cell.bounds.0 + origin, cell.bounds.1 + origin);
            let (low, high) = (low - around, high + around);
            let seen = !around.is_finite() || frustum.intersects_aabb(low, high);
            if !seen || cam.position.distance(cam.position.clamp(low, high)) > grass.draw_distance {
                continue;
            }
            let middle = (cell.bounds.0 + cell.bounds.1) * 0.5 + origin;
            let object = lit_at(scene, origin, middle);
            draws.shared.push(InstanceData {
                object: self.retained.objects.push_transient(object),
                reflection_probe: self.reflection_probes.probe_for(middle),
                proxy_volume: packed_proxy(0, lod.level(id)),
                motion: packed_motion(placed.motion, lod.fade(id)),
            });
            draws.batches.push(DrawBatch {
                key,
                uniform_slot: 0,
                instances: cell.clumps.clone(),
            });
        }
    }

    /// How far a clump of size 1 reaches from its foot, its sway included.
    fn clump_reach(&self, scene: &Scene, grass: &GrassRendererComponent, mesh: MeshHandle) -> f32 {
        let (low, high) = self
            .gpu_mesh_of(mesh)
            .map_or((Vec3::ZERO, Vec3::ZERO), |m| m.local_aabb);
        let material = grass.material.as_ref().and_then(|m| scene.materials.get(m));
        let lean = material.and_then(|m| {
            let layout = self.surface_shaders.built_params(m.shader.as_deref()?)?;
            layout.lean(&m.shader_params)
        });
        low.abs().max(high.abs()).length() * (1.0 + lean.unwrap_or(0.0))
    }

    fn clump_key(&mut self, scene: &Scene, grass: &GrassRendererComponent) -> Option<BatchKey> {
        let spec = grass.mesh.as_deref()?;
        let mesh = self.clump_mesh(scene, spec)?;
        let (key, material) = self.loose_key(scene, mesh, grass.material.as_ref());
        if material.is_some_and(|m| m.is_transparent()) {
            warn_transparent();
            return None;
        }
        Some(key)
    }
}

/// What a cell's clumps share: the ground's place, and the probes' light at its middle.
fn lit_at(scene: &Scene, origin: Vec3, middle: Vec3) -> ObjectData {
    let (use_sh, sh) = probe_sh_at(scene, middle);
    ObjectData {
        model_matrix: Mat4::from_translation(origin).to_cols_array(),
        use_sh,
        sh,
        occlusion: probe_occlusion_at(scene, middle),
        ..ObjectData::IDENTITY
    }
}

fn warn_transparent() {
    static TOLD: std::sync::Once = std::sync::Once::new();
    TOLD.call_once(|| {
        log::warn!("[Render] a GrassRenderer's Transparent material draws nothing: use Cutout");
    });
}
