//! The step's share: each mesh emitter's bounds, one read in flight at a time.

use super::EmitterKey;
use crate::passes::particles::gpu::Owed;
use crate::Renderer;

/// Its key, the group and slots its bounds are measured over, and what its buffer then holds.
type Measured = (EmitterKey, wgpu::BindGroup, u32, (f64, glam::Vec3));

impl Renderer {
    pub(in super::super) fn measure_solids(&mut self, owed: &[Owed]) -> Vec<Measured> {
        let gpu = &mut self.particle_renderer.gpu;
        let device = &self.device;
        let one = |(key, work, _, at): &Owed| {
            let e = gpu.emitters.get_mut(key)?;
            let free = e.solid.as_mut()?.bounds.collect(device);
            let changed = work.births > 0 || work.step.is_some();
            // Still ones' last read stands.
            if !(free && changed && e.dust.is_none()) {
                return None;
            }
            let slots = e.emitter.info[1];
            Some((*key, e.list_group(device, &gpu.solid)?, slots, *at))
        };
        owed.iter().filter_map(one).collect()
    }

    pub(in super::super) fn ask_bounds(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        measured: &[Measured],
    ) {
        let emitters = &mut self.particle_renderer.gpu.emitters;
        for (key, _, _, at) in measured {
            if let Some(solid) = emitters.get_mut(key).and_then(|e| e.solid.as_mut()) {
                solid.bounds.ask(&self.device, encoder, *at);
            }
        }
    }

    pub(in super::super) fn bounds_sent(
        &mut self,
        measured: &[Measured],
        sent: &wgpu::SubmissionIndex,
    ) {
        let emitters = &mut self.particle_renderer.gpu.emitters;
        for (key, ..) in measured {
            if let Some(solid) = emitters.get_mut(key).and_then(|e| e.solid.as_mut()) {
                solid.bounds.sent(sent);
            }
        }
    }
}
