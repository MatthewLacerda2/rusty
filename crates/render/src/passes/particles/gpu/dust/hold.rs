use glam::Vec3;

use super::Dust;
use crate::passes::particles::gpu::emitter::EmitterBuffers;
use rusty_components::particle::GpuSim;

impl EmitterBuffers {
    pub(crate) fn hold_dust(&mut self, device: &wgpu::Device, dissolves: bool) {
        match dissolves {
            true => _ = self.dust.get_or_insert_with(|| Dust::new(device)),
            false => self.dust = None,
        }
    }

    pub(crate) fn slots(&self, sim: &GpuSim) -> u32 {
        match self.dust.as_ref().is_some_and(Dust::alive) {
            true => self.capacity,
            false => sim.extent().min(self.capacity),
        }
    }

    pub(crate) fn pending(&self, sim: &GpuSim) -> Vec3 {
        sim.moved() - self.moved
    }
}
