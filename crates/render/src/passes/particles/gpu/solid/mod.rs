//! A `Gpu` emitter that draws meshes: one indirect draw through the forward shader, each instance
//! read from the particles' buffer (`particle_placed`), by the camera's sort for glass, else by a
//! list of the live slots. Opaque ones have a pass of their own, after the depth particles
//! collide with is kept: in it, debris would bounce off itself.

mod bounds;
mod draw;
mod gather;
mod measure;
mod pipelines;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use glam::Quat;

use super::emitter::EmitterBuffers;
use super::GpuParticles;
use crate::gpu::draw_buffers::DRAW_GROUP_BUFFERS;
use crate::gpu::kept::Kept;
use bounds::Bounds;
pub(crate) use gather::Debris;
pub(super) use pipelines::SolidPipelines;
use rusty_components::{ParticleEmitterComponent, ParticleRenderMode};
use rusty_scene::{Scene, SceneId};

pub(crate) type EmitterKey = (SceneId, u32);
pub(crate) type EmitterDraws = BTreeMap<EmitterKey, EmitterDraw>;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct EmitterDraw {
    pub turn: Quat,
    pub live: u32,
}

pub(super) struct Solid {
    pub(super) bounds: Bounds,
    /// (0, slot) pairs, as the sort's.
    slots: wgpu::Buffer,
    args: wgpu::Buffer,
    group: Kept<[wgpu::Buffer; 2], wgpu::BindGroup>,
    draw: Kept<[wgpu::Buffer; DRAW_GROUP_BUFFERS], wgpu::BindGroup>,
}

fn slots_buffer(device: &wgpu::Device, slots: u32) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("GPU Particle Live Slots"),
        size: 8 * u64::from(slots.max(1)),
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    })
}

impl Solid {
    fn new(device: &wgpu::Device) -> Self {
        use wgpu::BufferUsages as U;
        Self {
            bounds: Bounds::new(device),
            slots: slots_buffer(device, 1),
            args: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("GPU Particle Mesh Args"),
                size: 20,
                usage: U::STORAGE | U::INDIRECT | U::COPY_DST | U::COPY_SRC,
                mapped_at_creation: false,
            }),
            group: Kept::default(),
            draw: Kept::default(),
        }
    }
}

impl EmitterBuffers {
    pub(super) fn hold_solid(&mut self, device: &wgpu::Device, emitter: &ParticleEmitterComponent) {
        match emitter.render.mode == ParticleRenderMode::Mesh {
            true => _ = self.solid.get_or_insert_with(|| Solid::new(device)),
            false => self.solid = None,
        }
    }

    fn list_group(
        &mut self,
        device: &wgpu::Device,
        pipelines: &SolidPipelines,
    ) -> Option<wgpu::BindGroup> {
        let (uniform, particles) = (&self.uniform, &self.particles);
        let solid = self.solid.as_mut()?;
        let Solid {
            slots,
            args,
            bounds,
            group,
            ..
        } = solid;
        let key = [particles.clone(), slots.clone()];
        let make = || pipelines.group(device, uniform, [particles, slots, args, &bounds.buffer]);
        Some(group.get(key, make).clone())
    }
}

pub(super) fn sorts(scene: &Scene, emitter: &ParticleEmitterComponent) -> bool {
    match emitter.render.mode == ParticleRenderMode::Mesh {
        true => {
            let material = emitter.render.material.as_ref();
            let material = material.and_then(|m| scene.materials.get(m));
            material.is_some_and(|m| m.is_transparent())
        }
        false => emitter.blend == rusty_components::ParticleBlend::Alpha,
    }
}

impl GpuParticles {
    /// Once its camera's `debris` stage has run.
    pub(crate) fn solid_draw(&self, key: EmitterKey) -> Option<(&wgpu::BindGroup, &wgpu::Buffer)> {
        let e = self.emitters.get(&key)?;
        let solid = e.solid.as_ref()?;
        let args = e.sort.as_ref().map_or(&solid.args, |s| &s.args);
        Some((solid.draw.value()?, args))
    }
}
