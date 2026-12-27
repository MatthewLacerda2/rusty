use super::{EmitterDraw, EmitterDraws};
use crate::draw::batch::sort::{view_depth, TransparentOrder};
use crate::draw::batch::DrawItem;
use crate::draw::uniforms::{probe_occlusion_at, probe_sh_at};
use crate::gpu::uniforms::ObjectData;
use crate::passes::shadows::moves;
use crate::{Frustum, InstanceData, Renderer};
use rusty_components::ParticleEmitterComponent;
use rusty_scene::{Camera, Scene};

/// A camera's draws of the `Gpu` emitters that draw meshes.
#[derive(Default)]
pub(crate) struct Debris {
    pub opaque: Vec<DrawItem>,
    pub emitters: EmitterDraws,
}

impl Renderer {
    /// One item for the whole emitter, sorted with the glass by where the emitter stands, or kept
    /// apart from the solids. Out of view it draws nothing.
    pub(in crate::passes::particles) fn push_gpu_solid(
        &mut self,
        scene: &Scene,
        (cam, frustum): (&Camera, &Frustum),
        (id, emitter): (u32, &ParticleEmitterComponent),
        (transparent, debris): (&mut Vec<(DrawItem, TransparentOrder)>, &mut Debris),
    ) {
        // What a bake lights holds no particle.
        if self.capture.static_only {
            return;
        }
        let Some((mut key, glass)) = self.mesh_emitter_key(scene, emitter) else {
            return;
        };
        let of = (scene.id(), id);
        let (low, high) = self
            .gpu_mesh_of(key.mesh)
            .map_or((glam::Vec3::ZERO, glam::Vec3::ZERO), |m| m.local_aabb);
        let radius = match moves(&self.surface_shaders, key.pipeline) {
            true => f32::INFINITY,
            false => low.abs().max(high.abs()).length(),
        };
        let sim = &emitter.runtime.gpu;
        let Some(buffers) = self.particle_renderer.gpu.emitters.get(&of) else {
            return;
        };
        if buffers.slots(sim) == 0 || !buffers.in_view(sim, radius, frustum) {
            return;
        }
        let frame = buffers.emitter.frame;
        let origin = scene.world.world_position(id);
        let (use_sh, sh) = probe_sh_at(scene, origin);
        let object = self.retained.objects.push_transient(ObjectData {
            model_matrix: frame,
            use_sh,
            sh,
            occlusion: probe_occlusion_at(scene, origin),
            ..ObjectData::IDENTITY
        });
        key.emitter = Some(of);
        let item = DrawItem {
            key,
            instance: InstanceData {
                reflection_probe: self.reflection_probes.probe_for(origin),
                ..InstanceData::of(object)
            },
            depth: view_depth(origin, cam.position, cam.forward()),
            outline: false,
            dust: None,
        };
        let drawn = EmitterDraw {
            turn: emitter.gpu_turn(),
            live: emitter.live_count() as u32,
        };
        debris.emitters.insert(of, drawn);
        match glass {
            Some(priority) => {
                let depth = item.depth;
                transparent.push((item, TransparentOrder { priority, depth }));
            }
            None => debris.opaque.push(item),
        }
    }
}
