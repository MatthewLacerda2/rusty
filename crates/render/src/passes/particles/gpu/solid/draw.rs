use super::{slots_buffer, EmitterKey};
use crate::draw::batch::{DrawBatch, FrameDraws};
use crate::draw::camera::CameraCtx;
use crate::gpu::ops::{CountedEncoder as _, CountedQueue as _};
use crate::timing::GpuPass;
use crate::{RenderView, Renderer};
use rusty_scene::Camera;

impl Renderer {
    /// The camera's `debris` stage: what its mesh emitters' draws read, for the glass ones the
    /// passes after it draw too, then the opaque ones.
    pub(crate) fn draw_debris(&mut self, view: &RenderView, ctx: &mut CameraCtx) {
        let scene_pass = ctx.scene_pass.take();
        let draws = &ctx.solids.draws;
        if draws.emitters.is_empty() {
            return;
        }
        self.ready_solids(ctx.commands.encoder(), ctx.cam, draws);
        if draws.debris.is_empty() {
            return;
        }
        if let Some((frame, scene)) = &scene_pass {
            let encoder = ctx.commands.encoder();
            self.record_debris_pass(view, encoder, (frame, scene), &draws.debris);
        }
        self.frame_counters
            .count_forward(draws.debris.iter(), false);
    }

    fn ready_solids(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        cam: &Camera,
        draws: &FrameDraws,
    ) {
        let glass = draws.transparent.iter().filter_map(emitter_of);
        let glass: Vec<_> = glass.filter_map(|of| self.slots_of(of)).collect();
        let opaque = draws.debris.iter().filter_map(emitter_of);
        let opaque: Vec<_> = opaque.filter_map(|of| self.slots_of(of)).collect();
        self.sort_particles(encoder, cam, &glass);
        self.list_solids(encoder, &opaque);
        for key in draws.emitters.keys() {
            self.bind_solid(*key);
        }
    }

    /// The slots of the last upload, which is what the particles' buffer holds.
    fn slots_of(&self, (key, indices): (EmitterKey, u32)) -> Option<(EmitterKey, (u32, u32))> {
        let held = self.particle_renderer.gpu.emitters.get(&key)?;
        Some((key, (held.emitter.info[1].min(held.capacity), indices)))
    }

    fn list_solids(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        emitters: &[(EmitterKey, (u32, u32))],
    ) {
        let gpu = &mut self.particle_renderer.gpu;
        let mut groups = Vec::with_capacity(emitters.len());
        for (key, (slots, indices)) in emitters {
            let Some(e) = gpu.emitters.get_mut(key) else {
                continue;
            };
            let capacity = e.capacity;
            let Some(solid) = e.solid.as_mut() else {
                continue;
            };
            if solid.slots.size() < 8 * u64::from(capacity) {
                solid.slots = slots_buffer(&self.device, capacity);
            }
            let args: [u32; 5] = [*indices, 0, 0, 0, 0];
            (self.queue).counted_write_buffer(&solid.args, 0, bytemuck::cast_slice(&args));
            let group = e.list_group(&self.device, &gpu.solid);
            groups.extend(group.map(|g| (g, *slots)));
        }
        if groups.is_empty() {
            return;
        }
        let mut pass = encoder.counted_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("GPU Particle Live Slots"),
            timestamp_writes: self.gpu_timer.compute_writes(GpuPass::Particles),
        });
        for (group, slots) in &groups {
            gpu.solid.run_list(&mut pass, group, *slots);
        }
    }

    fn bind_solid(&mut self, key: EmitterKey) {
        let gpu = &mut self.particle_renderer.gpu;
        let Some(e) = gpu.emitters.get_mut(&key) else {
            return;
        };
        let Some(solid) = &mut e.solid else {
            return;
        };
        let slots = e.sort.as_ref().map_or(&solid.slots, |s| &s.order);
        let draws = &self.draw_buffers;
        let buffers = draws.particle_group_buffers(&e.particles, [slots, &e.lut]);
        let (device, layout) = (&self.device, &self.entity_bones_layout);
        solid.draw.get(buffers.map(Clone::clone), || {
            crate::gpu::draw_buffers::draw_group(device, layout, "GPU Particle Mesh Group", buffers)
        });
    }
}

fn emitter_of(batch: &DrawBatch) -> Option<(EmitterKey, u32)> {
    Some((batch.key.emitter?, batch.key.indices.len()))
}
