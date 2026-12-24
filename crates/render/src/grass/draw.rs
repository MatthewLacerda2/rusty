use std::ops::Range;

use glam::{Mat3, Mat4, Vec3};

use super::cull::{FieldRow, Judged};
use super::paint::Paint;
use super::thin::Thin;
use super::{Ground, Sowing};
use crate::draw::batch::{BatchKey, DrawBatch};
use crate::draw::proxy_volume;
use crate::gpu::draw_buffers::JointMatrix;
use crate::gpu::uniforms::ObjectData;
use crate::lod::{packed_motion, packed_proxy, LodSelection};
use crate::motion::MotionHistory;
use crate::passes::hiz::Culled;
use crate::passes::shadows::moves;
use crate::scene::MeshHandle;
use crate::{Frustum, InstanceData, Renderer};
use rusty_components::GrassRendererComponent;
use rusty_scene::{Camera, Scene};

/// A batch a cell; its `instances` are clumps.
#[derive(Default)]
pub(crate) struct GrassDraws {
    pub batches: Vec<DrawBatch>,
    /// By batch.
    pub shared: Vec<(InstanceData, Thin)>,
    /// By batch: its field, and its distances.
    pub spans: Vec<(u32, f32, f32)>,
    pub(super) fields: Vec<FieldRow>,
    pub grounds: Vec<MeshHandle>,
    pub culled: Option<Culled>,
    /// Read back.
    pub kept: Option<u32>,
    pub group: Option<wgpu::BindGroup>,
    pub moves: bool,
}

impl GrassDraws {
    /// None before the camera's upload.
    pub(crate) fn bound(&self) -> impl Iterator<Item = (&DrawBatch, &wgpu::BindGroup)> {
        let group = self.group.iter();
        group.flat_map(|g| self.batches.iter().map(move |b| (b, g)))
    }

    pub(crate) fn clumps(&self) -> u32 {
        let given = || self.batches.iter().map(|b| b.instances.len() as u32).sum();
        self.kept.unwrap_or_else(given)
    }
}

pub(crate) type GrassView<'a> = (&'a Camera, &'a Frustum, &'a LodSelection);

pub(super) struct Standing {
    pub clumps: Range<u32>,
    pub near: f32,
    pub far: f32,
}

pub(super) struct Meadow {
    pub origin: Vec3,
    pub key: BatchKey,
    /// Nearest first; the box is of the clumps' feet, in the world.
    pub cells: Vec<(Range<u32>, (Vec3, Vec3))>,
    /// How far its largest clump reaches from its foot; its sway goes `lean` past.
    pub size: f32,
    pub lean: f32,
    pub thin: Thin,
    row: FieldRow,
    ground: MeshHandle,
    world: Mat4,
    slot: u32,
    middle: Vec3,
    local_aabb: (Vec3, Vec3),
}

impl Meadow {
    pub(super) fn standing<'a>(
        &'a self,
        (cam, frustum): (&'a Camera, &'a Frustum),
    ) -> impl Iterator<Item = Standing> + 'a {
        self.cells.iter().filter_map(move |(clumps, (low, high))| {
            let near = cam.position.distance(cam.position.clamp(*low, *high));
            let wide = self.thin.widened(near + low.distance(*high));
            let around = Vec3::splat(self.size * wide + self.lean);
            let seen =
                !around.is_finite() || frustum.intersects_aabb(*low - around, *high + around);
            let count = self.thin.standing(clumps.len() as u32, near);
            (seen && count > 0).then(|| Standing {
                clumps: clumps.start..clumps.start + count,
                near,
                far: (cam.position - *low)
                    .abs()
                    .max((cam.position - *high).abs())
                    .length(),
            })
        })
    }

    fn push_cells(
        &self,
        (cam, frustum, _): GrassView,
        shared: InstanceData,
        draws: &mut GrassDraws,
    ) {
        let field = draws.fields.len() as u32;
        draws.fields.push(self.row);
        draws.grounds.push(self.ground);
        for cell in self.standing((cam, frustum)) {
            draws.shared.push((shared, self.thin));
            draws.spans.push((field, cell.near, cell.far));
            draws.batches.push(DrawBatch {
                key: self.key,
                uniform_slot: 0,
                instances: cell.clumps,
            });
        }
    }
}

impl Renderer {
    /// Call after the camera's solids are gathered, before they are uploaded.
    pub(crate) fn grass_draws(
        &mut self,
        scene: &Scene,
        view: GrassView,
        history: Option<&MotionHistory>,
        (joints, proxies): (&mut Vec<JointMatrix>, &mut proxy_volume::Frame),
    ) -> GrassDraws {
        let mut draws = GrassDraws::default();
        // What a bake lights would keep the shape of one seed.
        if self.capture.static_only {
            return draws;
        }
        let (cam, _, lod) = view;
        for id in scene.world.ids_with_grass_renderer() {
            let Some(grass) = scene.world.grass_renderer(id).map(|g| g.sanitized()) else {
                continue;
            };
            let near = (cam, lod, grass.draw_distance);
            let Some(meadow) = self.meadow(scene, (id, &grass), near) else {
                continue;
            };
            let mut motion = 0;
            let world = meadow.world;
            let last = history.and_then(|h| h.pose(id)).map(|p| p.model);
            if let Some(last) = last.filter(|&last| last != world) {
                let from = Mat4::from_translation(meadow.origin);
                joints.push((last * world.inverse() * from).to_cols_array());
                motion = joints.len() as u32;
            }
            draws.moves |= moves(&self.surface_shaders, meadow.key.pipeline);
            let mut shared = self.lit_as_ground(scene, id, &meadow, proxies);
            shared.proxy_volume = packed_proxy(shared.proxy_volume, lod.level(id));
            shared.motion = packed_motion(motion, lod.fade(id));
            meadow.push_cells(view, shared, &mut draws);
        }
        draws
    }

    fn lit_as_ground(
        &mut self,
        scene: &Scene,
        id: u32,
        meadow: &Meadow,
        proxies: &mut proxy_volume::Frame,
    ) -> InstanceData {
        let ground = *self.retained.objects.get(meadow.slot);
        let object = ObjectData {
            model_matrix: Mat4::from_translation(meadow.origin).to_cols_array(),
            ..ground
        };
        let proxy_volume = match ground.use_sh {
            1 => {
                let at = (meadow.world, meadow.local_aabb);
                self.proxy_volumes.push(scene, id, at, proxies)
            }
            _ => 0,
        };
        InstanceData {
            object: self.retained.objects.push_transient(object),
            reflection_probe: self.reflection_probes.probe_for(meadow.middle),
            proxy_volume,
            motion: 0,
        }
    }

    /// Grown out to `reach` metres; `None` where the ground is not drawn or grows none.
    pub(super) fn meadow(
        &mut self,
        scene: &Scene,
        (id, grass): (u32, &GrassRendererComponent),
        (cam, lod, reach): (&Camera, &LodSelection, f32),
    ) -> Option<Meadow> {
        let ground = self.retained.scene(scene.id())?.object(id)?;
        let drawn = self.camera_draws(ground, cam.culling_mask) && !lod.hides(id);
        if !drawn || ground.palette || !ground.world.is_finite() {
            return None;
        }
        let (world, mesh, slot) = (ground.world, ground.mesh, ground.slot);
        let (middle, local_aabb) = (ground.centre(ground.bounds), ground.local_aabb);
        let runs = ground.slots.iter().map(|s| s.key.indices.range()).collect();
        let key = self.clump_key(scene, grass)?;
        let (low, high) = self
            .gpu_mesh_of(key.mesh)
            .map_or((Vec3::ZERO, Vec3::ZERO), |m| m.local_aabb);
        let size = low.abs().max(high.abs()).length() * Sowing::of(grass).largest();
        self.keep_field(scene, (id, grass), (world, mesh), runs)?;
        let field = (scene.id(), id);
        let origin = world.w_axis.truncate();
        let gpu = (&self.device, &self.queue);
        let near = self.grass.grow(gpu, field, (cam.position - origin, reach));
        let grown = &self.grass.fields[&field].cells;
        let cells = near.iter().filter_map(|at| grown.get(at));
        let cells = cells.filter(|c| !c.clumps.is_empty());
        let placed = |b: (Vec3, Vec3)| (b.0 + origin, b.1 + origin);
        let lean = self.clump_lean(scene, grass);
        let judged = Judged::of(moves(&self.surface_shaders, key.pipeline), lean);
        let thin = Thin {
            whole: Thin::whole_to(size, cam),
            reach: grass.draw_distance,
            over_height: if high.y > 0.0 { high.y.recip() } else { 0.0 },
            dithers: f32::from(u8::from(lod.dithers())),
        };
        let lean = lean.unwrap_or(0.0);
        Some(Meadow {
            origin,
            key,
            cells: cells
                .map(|c| (c.clumps.clone(), placed(c.bounds)))
                .collect(),
            size,
            lean: size * lean,
            thin,
            row: FieldRow::new((origin, thin), (low, high), (judged, lean)),
            ground: mesh,
            world,
            slot,
            middle,
            local_aabb,
        })
    }

    /// `runs` are the ground's, one a material.
    fn keep_field(
        &mut self,
        scene: &Scene,
        (id, grass): (u32, &GrassRendererComponent),
        (world, mesh): (Mat4, MeshHandle),
        runs: Vec<Range<u32>>,
    ) -> Option<()> {
        let held = scene.world.mesh(id)?;
        let from = Ground {
            mesh,
            revision: held.revision,
            turned: Mat3::from_mat4(world),
            max_slope: grass.max_slope,
        };
        let mask = self.grass.masks.of(grass);
        let runs = runs.into_iter().enumerate();
        let runs = runs.map(|(i, run)| (run, scene.material_entry_at(id, i).map(|(_, m)| m)));
        let paint = Paint::of(runs, &mut self.grass.colours);
        let sown = (Sowing::of(grass), mask, paint);
        self.grass.field((scene.id(), id), &held, (from, sown));
        Some(())
    }

    /// Per metre a clump reaches.
    fn clump_lean(&self, scene: &Scene, grass: &GrassRendererComponent) -> Option<f32> {
        let material = grass.material.as_ref().and_then(|m| scene.materials.get(m));
        material.and_then(|m| {
            let layout = self.surface_shaders.built_params(m.shader.as_deref()?)?;
            layout.lean(&m.shader_params)
        })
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

fn warn_transparent() {
    static TOLD: std::sync::Once = std::sync::Once::new();
    TOLD.call_once(|| {
        log::warn!("[Render] a GrassRenderer's Transparent material draws nothing: use Cutout");
    });
}
