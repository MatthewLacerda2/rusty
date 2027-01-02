use crate::gpu::commands::Commands;
use crate::gpu::ops::CountedQueue as _;
use glam::Vec3;

use super::atlas::{self, Around, Held, Reach};
use super::cascades::Cascade;
use super::casters::CasterFrame;
use super::{cascades, CascadeUniform};
use crate::clusters::{self, ClusterGrid};
use crate::grass::GrassCaster;
use crate::lod::mesh_levels::CastLevels;
use crate::lod::LodSelection;
use crate::Renderer;
use rusty_components::{LightType, ShadowSettings};
use rusty_core::settings::quality::ShadowQuality;
use rusty_scene::{Camera, Scene};

impl Renderer {
    /// Once a frame, before the camera stack draws, so every stacked camera samples the same maps.
    pub(crate) fn run_shadow_passes(
        &mut self,
        commands: &mut Commands,
        scene: &Scene,
        (camera, aspect, capture): (&Camera, f32, bool),
        (settings, lod, levels): (&ShadowSettings, &LodSelection, CastLevels),
    ) {
        let threshold = self.quality.mesh_lod_threshold;
        (self.shadow_renderer).follow_levels(threshold, self.capture.static_only);
        let quality = self.shadow_quality();
        let ids = self.settle_shadow_maps(commands, scene, (camera, capture));
        let at = (camera, aspect);
        let fitted = frame_cascades(scene, self.capture.static_only, at, (settings, &quality));
        self.upload_cascades(camera, &fitted);
        self.shadow_renderer.instancing = self.instancing;
        let masking = self.masking_statics(scene);
        let sun = live_sun_id(scene, false);
        self.shadow_renderer.sun_statics = !(masking && sun.is_some_and(|id| masked(scene, id)));
        self.shadow_renderer.update_cascades(&self.queue, fitted);
        let time = self.capture.shader_time(scene);
        self.shadow_renderer
            .set_view(&self.queue, camera.position, time);
        self.plan_shadow_atlas(scene, (camera, aspect, capture), &quality, (masking, &ids));

        let grass = self.nearest_grass(scene, (camera, lod), capture);
        let encoder = commands.encoder();
        let small = self.small_object_cull(camera);
        let objects = self
            .retained
            .scene(scene.id())
            .expect("the `extract` frame stage ran");
        let frame = CasterFrame {
            device: &self.device,
            queue: &self.queue,
            scene,
            objects,
            gpu_meshes: &self.gpu_meshes,
            meshes: &self.retained.meshes,
            materials: &self.materials,
            records: &self.retained.records,
            surfaces: &self.surface_shaders,
            timer: &self.gpu_timer,
            statics: objects.statics_key(scene),
            small,
            levels,
            grass: &grass,
            clumps: self.grass.buffer(),
            skins: self.draw_buffers.skins(),
        };
        if self.casts_shadows() {
            match capture {
                true => (self.shadow_renderer).render_capture_cascades(encoder, &frame, lod),
                false => (self.shadow_renderer).render_cascades(encoder, &frame, lod),
            }
        }
        let bake = self.shadow_renderer.render_atlas(encoder, &frame, lod);
        self.frame_counters.shadow_atlas_cached = bake.cached;
        self.frame_counters.shadow_atlas_rebaked = bake.rebaked;
        if capture && !self.capture.static_only {
            self.realtime_probes.stats.tiles_baked += bake.rebaked;
        }
    }
}

impl Renderer {
    fn upload_cascades(&self, camera: &Camera, fitted: &[Cascade]) {
        let sampled = if self.casts_shadows() { fitted } else { &[] };
        let uniform = CascadeUniform::new(sampled, camera.position, camera.forward());
        self.queue.counted_write_buffer(
            &self.shadow_uniform_buffer,
            0,
            bytemuck::bytes_of(&uniform),
        );
    }

    fn nearest_grass(
        &mut self,
        scene: &Scene,
        view: (&Camera, &LodSelection),
        capture: bool,
    ) -> Vec<GrassCaster> {
        let nearest = self.shadow_renderer.cascades.first().copied();
        let nearest = nearest.filter(|_| self.casts_shadows() && !capture);
        nearest.map_or_else(Vec::new, |c| self.grass_casters(scene, view, c.light_space))
    }

    fn plan_shadow_atlas(
        &mut self,
        scene: &Scene,
        (camera, aspect, capture): (&Camera, f32, bool),
        quality: &ShadowQuality,
        (masking, ids): (bool, &[u32]),
    ) {
        let view_proj = camera.build_view_projection(aspect);
        let grid = ClusterGrid::new(camera, aspect);
        let staged = self.clusters.staged();
        let mut requests = clusters::shadow_requests(&grid, &staged);
        let casts = self.casts_shadows();
        if !casts {
            requests.clear();
        }
        let frame = atlas::Frame {
            lights: &requests,
            ids,
            view_proj,
            eye: camera.position,
            size: self.shadow_renderer.atlas.size(),
            reach: Reach::of(quality.lamp_distance),
        };
        let plan = if self.capture.static_only || !casts {
            atlas::plan(&frame)
        } else {
            debug_assert_eq!(ids.len(), requests.len(), "an id per staged light");
            // A cube face's corner is √3 as far as its centre.
            let far = camera.far * 3f32.sqrt();
            let lights = &staged;
            let atlas = &mut self.shadow_renderer.atlas;
            atlas.plan_live(scene, &frame, capture.then_some(Around { lights, far }))
        };
        let mut plan = plan;
        for &(light, first_tile) in &plan.shadows {
            self.clusters.set_shadow(light, first_tile);
        }
        if masking {
            keep_masked_statics_out(scene, (&requests, ids), &mut plan);
        }
        self.upload_local_lights();
        let c = &mut self.frame_counters;
        c.shadowed_lights = plan.shadows.len() as u32;
        c.shadow_lights_dropped = plan.dropped;
        c.shadow_atlas_tiles = plan.tiles.len() as u32;
        c.shadow_atlas_texels = plan.texels();
        // A held-back resize is history: drawing the frame again counts towards it.
        let growing = !capture && self.shadow_renderer.atlas.fit.growing();
        c.history_passes += u32::from(plan.resizing || growing);
        self.shadow_renderer.atlas.update(&self.queue, plan.tiles);
    }
}

impl Renderer {
    /// A realtime probe's six faces start.
    pub(crate) fn begin_capture_shadows(&mut self) {
        let size = self.lamp_atlas_size();
        (self.shadow_renderer.atlas.capture).begin(self.quality.shadows, size);
    }

    /// Whether the faces a realtime probe drew no longer match its next, so it starts over.
    pub(crate) fn capture_shadows_tore(&mut self, scene: &Scene) -> bool {
        let (quality, size) = (self.quality.shadows, self.lamp_atlas_size());
        let atlas = &mut self.shadow_renderer.atlas;
        let held = Held::of(&atlas.slots, scene, size);
        (atlas.capture).tore(held, quality, |id| scene.world.contains(id))
    }

    fn casts_shadows(&self) -> bool {
        self.switches.casts_shadows(self.capture.shadows) && self.shadow_quality().active
    }

    fn masking_statics(&self, scene: &Scene) -> bool {
        use rusty_core::settings::quality::ShadowmaskMode;
        use rusty_scene::lighting::MixedLightingMode;
        let on = scene.lighting_settings.mixed_lighting_mode == MixedLightingMode::Shadowmask;
        let plain = self.quality.shadowmask_mode == ShadowmaskMode::Shadowmask;
        !self.capture.static_only && on && plain && self.lightmaps.masked() && !fog_on(scene)
    }
}

fn masked(scene: &Scene, id: u32) -> bool {
    scene.mask_channel(id).is_some()
}

pub(super) fn fog_on(scene: &Scene) -> bool {
    let world = &scene.world;
    world.ids_with_camera().into_iter().any(|id| {
        rusty_scene::camera::camera_volume(scene, id).is_some_and(|v| v.volumetric_fog.active)
    })
}

fn keep_masked_statics_out(
    scene: &Scene,
    (requests, ids): (&[(clusters::LocalLight, bool)], &[u32]),
    plan: &mut atlas::AtlasPlan,
) {
    for &(light, first) in &plan.shadows {
        if !ids.get(light).is_some_and(|&id| masked(scene, id)) {
            continue;
        }
        let faces = if requests[light].0.one_frustum() {
            1
        } else {
            6
        };
        let first = first as usize;
        for tile in plan.tiles.iter_mut().skip(first).take(faces) {
            tile.statics = false;
        }
    }
}

/// In `clusters::local_lights`' order: each light's tiles are kept under its id.
pub(crate) fn local_light_ids(scene: &Scene, capture: bool) -> Vec<u32> {
    let world = &scene.world;
    (world.ids_with_light().into_iter())
        .filter(|&id| world.is_active_in_hierarchy(id))
        .filter(|&id| {
            world.light(id).is_some_and(|light| {
                crate::clusters::drawn_mode(scene, id, &light).renders_live(capture)
                    && matches!(
                        light.light_type,
                        LightType::Point | LightType::Spotlight | LightType::Area
                    )
            })
        })
        .collect()
}

fn frame_cascades(
    scene: &Scene,
    capture: bool,
    (camera, aspect): (&Camera, f32),
    (settings, quality): (&ShadowSettings, &ShadowQuality),
) -> Vec<Cascade> {
    if !quality.active {
        return Vec::new();
    }
    let settings = ShadowSettings {
        distance: settings.distance * quality.sun_distance_scale,
        ..*settings
    };
    live_sun(scene, capture).map_or_else(Vec::new, |dir| {
        cascades::fit(camera, aspect, dir, &settings, quality.sun_resolution)
    })
}

fn live_sun(scene: &Scene, capture: bool) -> Option<Vec3> {
    let id = live_sun_id(scene, capture)?;
    Some(scene.world.transform_direction(id, Vec3::NEG_Z).normalize())
}

fn live_sun_id(scene: &Scene, capture: bool) -> Option<u32> {
    let mut sun = None;
    for id in scene.world.ids_with_light() {
        if !scene.world.is_active_in_hierarchy(id) {
            continue;
        }
        let light = scene.world.light(id).expect("id came from ids_with_light");
        let live = crate::clusters::drawn_mode(scene, id, &light).renders_live(capture);
        if light.light_type == LightType::Directional && live {
            sun = Some(id);
        }
    }
    sun
}

#[cfg(test)]
#[path = "frame_tests.rs"]
mod frame_tests;
