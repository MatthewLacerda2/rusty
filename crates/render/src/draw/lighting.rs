use crate::gpu::ops::CountedQueue as _;
use glam::Vec3;

use crate::gpu::uniforms::{panorama, ProceduralSkyUniform, MAX_DIRECTIONAL_LIGHTS};
use crate::ibl::cubemap_capture::CaptureMode;
use crate::ibl::reflection_probes::{ReflectionProbeUniform, MAX_REFLECTION_PROBES};
use crate::{AmbientLightUniform, DirectionalLightUniform, LightingUniform};
use rusty_core::settings::quality::ShadowmaskMode;
use rusty_scene::lighting::{DiffuseModel, MixedLightingMode};
use rusty_scene::{LightType, Scene};

pub(crate) fn default_lighting_uniform(scene: &Scene) -> LightingUniform {
    LightingUniform {
        ambient: scene_ambient(scene),
        sky: ProceduralSkyUniform::from_settings(&scene.sky),
        panorama: panorama(&scene.skybox),
        dir_lights: [bytemuck::Zeroable::zeroed(); MAX_DIRECTIONAL_LIGHTS],
        num_dir_lights: 0,
        sky_textured: 0.0,
        diffuse_wrap: match scene.lighting_settings.diffuse_model {
            DiffuseModel::Lambert => 0.0,
            DiffuseModel::HalfLambert => 1.0,
        },
        baked_specular: 1.0,
        shadowmask: 0.0,
        masks_bound: 0.0,
        num_baked_dir_lights: 0,
        _pad_baked_dir_lights: 0.0,
        refl_probes: [Default::default(); MAX_REFLECTION_PROBES],
    }
}

pub(crate) fn scene_ambient(scene: &Scene) -> AmbientLightUniform {
    let drawn = scene.drawn_ambient();
    let [sky, equator, ground] = drawn.gradient.unwrap_or([Vec3::ZERO; 3]);
    let mode = match (drawn.skybox, drawn.gradient) {
        (Some(_), _) => 2.0,
        (None, Some(_)) => 1.0,
        (None, None) => 0.0,
    };
    let mut sky_sh = [[0.0; 4]; 9];
    if let rusty_scene::AmbientRadiance::Sky(sh) = drawn.radiance() {
        for (out, c) in sky_sh.iter_mut().zip(sh.convolved_over_pi().coeffs) {
            *out = [c[0], c[1], c[2], 0.0];
        }
    }
    AmbientLightUniform {
        color: drawn.color.to_array(),
        intensity: drawn.intensity,
        gradient_sky: sky.to_array(),
        mode,
        gradient_equator: equator.to_array(),
        _pad_equator: 0.0,
        gradient_ground: ground.to_array(),
        _pad_ground: 0.0,
        sky_sh,
    }
}

pub(crate) fn apply_scene_lights(
    lighting_uniform: &mut LightingUniform,
    scene: &Scene,
    capture: bool,
) {
    let mut dirs = Vec::new();
    let mut baked = Vec::new();
    for id in scene.world.ids_with_light() {
        if !scene.world.is_active_in_hierarchy(id) {
            continue;
        }
        let light = scene.world.light(id).expect("id came from ids_with_light");
        let mode = crate::clusters::drawn_mode(scene, id, &light);
        let slots = match light.light_type {
            LightType::Directional if mode.renders_live(capture) => &mut dirs,
            LightType::Directional if mode.bakes_direct() && scene.lightmaps.bakes_direct(id) => {
                &mut baked
            }
            LightType::Ambient
            | LightType::Directional
            | LightType::Point
            | LightType::Spotlight
            | LightType::Area => continue,
        };
        slots.push(DirectionalLightUniform {
            direction: scene.world.transform_direction(id, Vec3::NEG_Z).to_array(),
            _pad1: 0.0,
            color: light.color.to_array(),
            intensity: light.intensity,
            baked: f32::from(u8::from(mode.bakes_direct())),
            bounce_baked: f32::from(u8::from(scene.lightmaps.baked_light(id))),
            mask_channel: scene.mask_channel(id).map_or(-1.0, f32::from),
            _pad2: 0.0,
        });
    }
    // Slot 0 is the shadowed one: the last live directional, as `shadows::frame::live_sun_id`
    // picks.
    if let Some(sun) = dirs.pop() {
        dirs.insert(0, sun);
    }
    dirs.truncate(MAX_DIRECTIONAL_LIGHTS);
    let live = dirs.len();
    dirs.extend(baked);
    dirs.truncate(MAX_DIRECTIONAL_LIGHTS);
    lighting_uniform.dir_lights[..dirs.len()].copy_from_slice(&dirs);
    lighting_uniform.num_dir_lights = live as u32;
    lighting_uniform.num_baked_dir_lights = (dirs.len() - live) as u32;
}

pub(crate) fn shadowmask_mode(scene: &Scene, quality: ShadowmaskMode) -> f32 {
    let on = scene.lighting_settings.mixed_lighting_mode == MixedLightingMode::Shadowmask;
    match (on && !scene.lightmaps.channels.is_empty(), quality) {
        (false, _) => 0.0,
        (true, ShadowmaskMode::Shadowmask) => 1.0,
        (true, ShadowmaskMode::DistanceShadowmask) => 2.0,
    }
}

impl crate::Renderer {
    pub(super) fn upload_lighting(&mut self, scene: &Scene) {
        let lighting_uniform = self.build_lighting_uniform(scene);
        self.queue.counted_write_buffer(
            &self.lighting_buffer,
            0,
            lit_bytes(&lighting_uniform, self.reflection_probes.uniforms().len()),
        );
        let mut lights = crate::clusters::local_lights(scene, self.capture.static_only);
        let distance = self.shadow_quality().lamp_distance;
        (lights.iter_mut()).for_each(|(light, _)| light.limit_shadow(distance));
        self.clusters.stage(lights);
        let particles = crate::passes::particles::particle_lights(scene, self.capture.static_only);
        self.clusters.stage_particles(particles);
        self.begin_counters(scene);
    }

    fn build_lighting_uniform(&self, scene: &Scene) -> LightingUniform {
        let mut lighting_uniform = default_lighting_uniform(scene);
        apply_scene_lights(&mut lighting_uniform, scene, self.capture.static_only);
        if !self.capture.static_only {
            lighting_uniform.shadowmask = shadowmask_mode(scene, self.quality.shadowmask_mode);
            lighting_uniform.masks_bound = f32::from(u8::from(self.lightmaps.masked()));
        }
        let probes = self.reflection_probes.uniforms();
        lighting_uniform.refl_probes[..probes.len()].copy_from_slice(probes);
        apply_capture(&mut lighting_uniform, self.capture);
        if self.skybox_texture.is_some() || self.sky_fade.view().is_some() {
            lighting_uniform.sky_textured = 1.0;
        }
        lighting_uniform
    }
}

/// Up to the last of `probes` resident: no draw names a slot past them. Slot 0 always, whose
/// fallback flag every draw reads.
fn lit_bytes(uniform: &LightingUniform, probes: usize) -> &[u8] {
    let records = probes.max(1) * std::mem::size_of::<ReflectionProbeUniform>();
    let end = std::mem::offset_of!(LightingUniform, refl_probes) + records;
    &bytemuck::bytes_of(uniform)[..end]
}

pub(crate) fn apply_capture(uniform: &mut LightingUniform, capture: CaptureMode) {
    if capture.static_only {
        uniform.baked_specular = 0.0;
        for probe in &mut uniform.refl_probes {
            probe.params[3] = 0.0;
        }
    }
}

#[cfg(test)]
#[path = "lighting_tests.rs"]
mod lighting_tests;
