use super::{EmitterDraw, EmitterDraws};
use crate::draw::batch::sort::TransparentOrder;
use crate::draw::batch::{BatchKey, DrawItem};
use crate::passes::shadows::moves;
use crate::{Frustum, Renderer};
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
    /// apart from the solids. Out of view it draws nothing. One yet to shed its first flakes
    /// this frame is an item too.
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
        let radius = self.solid_radius(&key);
        let sim = &emitter.runtime.gpu;
        let Some(buffers) = self.particle_renderer.gpu.emitters.get(&of) else {
            return;
        };
        let dusts = self.particle_renderer.gpu.dusts(of);
        if (buffers.slots(sim) == 0 && !dusts) || !buffers.in_view(sim, radius, frustum) {
            return;
        }
        let frame = buffers.emitter.frame;
        key.emitter = Some(of);
        let at = (scene.world.world_position(id), frame);
        let lists = (&mut debris.opaque, transparent);
        self.push_placed((scene, cam), (key, glass), at, lists);
        let drawn = EmitterDraw {
            turn: emitter.gpu_turn(),
            live: emitter.live_count() as u32,
        };
        debris.emitters.insert(of, drawn);
    }

    /// Of the mesh at size 1, about its origin; infinite where its material moves it further.
    fn solid_radius(&self, key: &BatchKey) -> f32 {
        if moves(&self.surface_shaders, key.pipeline) {
            return f32::INFINITY;
        }
        let mesh = self.gpu_mesh_of(key.mesh).map(|m| m.local_aabb);
        mesh.map_or(0.0, |(low, high)| low.abs().max(high.abs()).length())
    }
}
