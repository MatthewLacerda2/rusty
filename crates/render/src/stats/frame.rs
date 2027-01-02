use super::RenderCounters;
use crate::draw::batch::DrawBatch;
use crate::draw::resources::SolidResources;
use crate::gpu::textures::compressed::gpu_bytes;
use crate::gpu::uniforms::MAX_DIRECTIONAL_LIGHTS;
use crate::passes::particles::ParticleDraws;
use crate::{RenderView, Renderer};
use rusty_scene::{LightType, Scene};

impl Renderer {
    pub fn resident_textures(&self) -> impl Iterator<Item = &wgpu::Texture> {
        let fallbacks = self.texture_fallbacks.values();
        self.gpu_textures
            .values()
            .chain(fallbacks)
            .map(|t| &t.texture)
            .chain(self.stand_ins.textures())
    }

    /// [`Self::resident_textures`]' bytes, the maps' kept until an upload comes or goes.
    pub(crate) fn texture_bytes(&mut self) -> u64 {
        let of = (
            self.gpu_textures.revision(),
            self.texture_fallbacks.revision(),
        );
        let maps = match self.streaming.map_bytes {
            Some((seen, bytes)) if seen == of => bytes,
            _ => {
                let maps = self.gpu_textures.values();
                let maps = maps.chain(self.texture_fallbacks.values());
                maps.map(|t| gpu_bytes(&t.texture)).sum()
            }
        };
        self.streaming.map_bytes = Some((of, maps));
        maps + self.stand_ins.textures().map(gpu_bytes).sum::<u64>()
    }

    pub(crate) fn begin_frame_clocks(&mut self, level_change: bool) {
        self.gpu_timer.begin_frame(level_change);
        // Zero the GPU call counts: what ran before the render is counted on no frame.
        crate::gpu::ops::take();
    }

    pub(crate) fn begin_counters(&mut self, scene: &Scene) {
        let (lights, lights_dropped) = count_lights(scene);
        self.frame_counters = RenderCounters {
            lights,
            lights_dropped,
            ..Default::default()
        };
        self.occlusion_cameras.clear();
        self.shadow_renderer.drawn.clear();
        self.shadow_renderer.culls = Default::default();
    }

    pub(crate) fn count_camera(&mut self, solids: &SolidResources, particles: ParticleDraws) {
        let c = &mut self.frame_counters;
        let culled = solids.culled.as_ref();
        let clustered = culled.and_then(|c| c.clusters.as_ref());
        let clustered = clustered.map_or(&[][..], |c| &c.draws[..]);
        let sprung = |b: &&DrawBatch| b.key.emitter.is_some();
        let glass = solids.draws.transparent.iter();
        c.add_draws(draws_of(glass.clone().filter(|b| !sprung(b)), &[]));
        let emitted = solids.draws.debris.iter().chain(glass.filter(sprung));
        let live = |b: &DrawBatch| {
            let drawn = b
                .key
                .emitter
                .and_then(|key| solids.draws.emitters.get(&key));
            (b.key.indices.len(), drawn.map_or(0, |e| e.live))
        };
        c.add_draws(emitted.map(live));
        let draws = draws_of(solids.draws.opaque.iter(), clustered);
        match culled {
            Some(culled) => {
                c.add_read_draws(draws, culled.triangles.map(|t| t.last));
                c.cluster_draws += clustered
                    .iter()
                    .flatten()
                    .map(|j| j.len() as u32)
                    .sum::<u32>();
            }
            None => c.add_draws(draws),
        }
        let grass = &solids.draws.opaque.grass;
        let read = grass.culled.as_ref().and_then(|c| c.triangles);
        c.add_read_draws(draws_of(grass.batches.iter(), &[]), read.map(|t| t.last));
        c.grass_clumps += grass.clumps();
        c.visible_entities += solids.visible;
        c.cull_tested += solids.culls.tested;
        c.culled_entities += solids.culls.culled;
        c.size_culled_entities += solids.culls.size_culled;
        c.lod_hidden_entities += solids.culls.lod_hidden;
        c.mesh_lod_draws += solids.culls.levels.draws;
        c.mesh_lod_triangles_saved += solids.culls.levels.triangles;
        c.occlusion_culled += solids.culls.occluded;
        c.draw_calls += particles.draw_calls;
        c.particles_drawn += particles.instances + solids.mesh_particles;
    }

    pub(crate) fn finish_counters(&mut self, view: &RenderView) {
        let texture_bytes = self.texture_bytes();
        let stand_in_bytes = self.stand_ins.mesh_bytes();
        let ray_tree_bytes = self.ray_tree_bytes();
        let ray_tree_objects = self.ray_traced_objects();
        let ray_tree_hardware = self.ray_trees_in_hardware();
        let realtime = self.realtime_probe_bytes();
        let c = &mut self.frame_counters;
        c.shadow_draws = self.shadow_renderer.drawn.len() as u32;
        let culls = self.shadow_renderer.culls;
        c.shadow_cull_tested = culls.tested;
        c.shadow_frustum_culled = culls.frustum;
        c.shadow_size_culled = culls.size;
        c.shadow_occlusion_culled = culls.occlusion;
        c.shadow_gather_us = culls.gather_us;
        let before = c.triangles;
        c.add_draws(self.shadow_renderer.drawn.iter().copied());
        c.shadow_triangles = c.triangles - before;
        c.ui_draws = view.ui.last_batches() as u32;
        c.ui_meshed = view.ui.last_meshed() as u32;
        c.ui_laid_out = view.ui.last_laid_out().into();
        c.ui_relaid = view.ui.last_relaid();
        c.ui_mask_passes = view.ui.last_mask_passes();
        c.ui_blur_passes = view.ui.last_blur_passes();
        c.ui_outline_passes = view.ui.last_outline_passes();
        c.draw_calls += c.ui_draws;
        c.texture_bytes = texture_bytes;
        c.lightmap_bytes = self.lightmaps.gpu_bytes();
        c.reflection_bytes = self.reflection_probes.gpu_bytes() + realtime;
        c.realtime_probe_faces = self.realtime_probes.stats.faces;
        c.realtime_probe_tiles_baked = self.realtime_probes.stats.tiles_baked;
        c.realtime_probes_waiting = self.realtime_probes.stats.waiting;
        c.history_passes += u32::from(self.realtime_probes.stats.pending);
        c.mesh_count = self.gpu_meshes.len() as u32;
        c.mesh_bytes = self
            .gpu_meshes
            .values()
            .map(crate::GpuMesh::bytes)
            .sum::<u64>()
            + stand_in_bytes;
        c.cluster_pool_bytes = self.hiz.clusters.pool.leased_bytes();
        c.ray_tree_bytes = ray_tree_bytes;
        c.ray_tree_objects = ray_tree_objects;
        c.ray_tree_hardware = ray_tree_hardware;
        c.uploads = std::mem::take(&mut self.uploads);
        c.uploads
            .add_all(std::mem::take(&mut self.lightmaps.uploads));
        #[cfg(any(test, feature = "dev"))]
        crate::gpu::ops::run_planted(&self.device, &self.queue);
        self.frame_counters.ops = crate::gpu::ops::take();
    }
}

impl RenderCounters {
    pub(crate) fn add_draws(&mut self, draws: impl IntoIterator<Item = (u32, u32)>) {
        self.add_read_draws(draws, None);
    }

    pub(crate) fn add_read_draws(
        &mut self,
        draws: impl IntoIterator<Item = (u32, u32)>,
        read: Option<u64>,
    ) -> u64 {
        let mut whole = 0;
        for (indices, instances) in draws {
            self.draw_calls += 1;
            whole += u64::from(indices / 3) * u64::from(instances);
        }
        let triangles = read.unwrap_or(whole);
        self.triangles += triangles;
        triangles
    }
}

/// `(active lights, lights with no slot)`, as `draw::lighting::apply_scene_lights` fills slots.
pub(crate) fn count_lights(scene: &Scene) -> (u32, u32) {
    let mut per_type = [0u32; 5];
    for id in scene.world.ids_with_light() {
        if !scene.world.is_active_in_hierarchy(id) {
            continue;
        }
        let Some(light) = scene.world.light(id) else {
            continue;
        };
        per_type[match light.light_type {
            LightType::Point => 0,
            LightType::Directional
                if !crate::clusters::drawn_mode(scene, id, &light).renders_live(false) =>
            {
                4
            }
            LightType::Area => 4,
            LightType::Directional => 1,
            LightType::Spotlight => 2,
            LightType::Ambient => 3,
        }] += 1;
    }
    let dropped =
        per_type[1].saturating_sub(MAX_DIRECTIONAL_LIGHTS as u32) + per_type[3].saturating_sub(1);
    (per_type.iter().sum(), dropped)
}

pub(super) fn draws_of<'a>(
    batches: impl Iterator<Item = &'a DrawBatch> + 'a,
    clustered: &'a [Option<std::ops::Range<u32>>],
) -> impl Iterator<Item = (u32, u32)> + 'a {
    batches.enumerate().flat_map(move |(i, b)| {
        let n = b.instances.len() as u32;
        let split = clustered.get(i).is_some_and(Option::is_some);
        let (calls, per) = if split { (n, 1) } else { (1, n) };
        std::iter::repeat_n((b.key.indices.len(), per), calls as usize)
    })
}

impl RenderCounters {
    pub(crate) fn count_forward<'a>(
        &mut self,
        batches: impl Iterator<Item = &'a DrawBatch>,
        primed: bool,
    ) {
        for batch in batches {
            let count = match (batch.key.in_prepass(), primed) {
                (false, _) => &mut self.forward_unlit,
                (true, true) => &mut self.forward_lit_primed,
                (true, false) => &mut self.forward_lit_unprimed,
            };
            *count += 1;
        }
    }
}
