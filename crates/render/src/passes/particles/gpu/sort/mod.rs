//! An alpha or glass `Gpu` emitter's draw order per camera (`particles_sort.wgsl`), made again
//! before every draw that reads it. Only an emitter a camera draws allocates one.

mod pipelines;
#[cfg(test)]
mod tests;

use glam::Vec3;
use rusty_components::rendering::camera::Projection;
use rusty_scene::{Camera, SceneId};

use super::emitter::EmitterBuffers;
use crate::gpu::ops::{CountedEncoder as _, CountedQueue as _};
use crate::timing::GpuPass;
use crate::Renderer;
pub(super) use pipelines::SortPipelines;
use pipelines::Stage;

/// An emitter's key, its slots and a particle's indices.
pub(super) type Sorted = ((SceneId, u32), (u32, u32));

/// The shader's `TILE`.
const TILE: u32 = 256;
/// Even, so the order ends in `pairs[0]`.
const DIGITS: u32 = 4;
const BINS: u32 = 16;
const STRIDE: u64 = 256;

/// The shader's `Sort`.
#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct SortUniform {
    frame: [f32; 16],
    eye: [f32; 4],
    forward: [f32; 4],
    range: [f32; 4],
    info: [u32; 4],
}

/// Near, one over the keys' range, and 1 for logarithmic keys (perspective).
fn key_range(camera: &Camera) -> [f32; 4] {
    if matches!(camera.projection, Projection::Orthographic { .. }) {
        let span = (camera.far - camera.near).max(1e-3);
        return [camera.near, span.recip(), 0.0, 0.0];
    }
    let near = camera.near.max(1e-3);
    let ratio = (camera.far / near).max(1.001);
    [near, ratio.ln().recip(), 1.0, 0.0]
}

pub(crate) struct EmitterSort {
    /// A grown emitter's is new: the groups are remade.
    particles: wgpu::Buffer,
    pub(super) order: wgpu::Buffer,
    uniform: wgpu::Buffer,
    pub(crate) args: wgpu::Buffer,
    groups: [wgpu::BindGroup; 2],
    pub(crate) draw: wgpu::BindGroup,
}

impl EmitterSort {
    fn record(&self, pass: &mut wgpu::ComputePass<'_>, pipelines: &SortPipelines, slots: u32) {
        let tiles = slots.div_ceil(TILE);
        let blocks = (BINS * tiles).div_ceil(TILE);
        // Keys are written to `pairs[0]`.
        pipelines.run(pass, Stage::Keys, (&self.groups[1], 0), tiles);
        for digit in 0..DIGITS {
            let at = (&self.groups[digit as usize % 2], digit * STRIDE as u32);
            pipelines.run(pass, Stage::Count, at, tiles);
            pipelines.run(pass, Stage::ScanBlocks, at, blocks);
            pipelines.run(pass, Stage::ScanSums, at, 1);
            pipelines.run(pass, Stage::AddSums, at, blocks);
            pipelines.run(pass, Stage::Scatter, at, tiles);
        }
    }

    fn upload(
        &self,
        queue: &wgpu::Queue,
        camera: &Camera,
        emitter: &EmitterBuffers,
        (slots, indices): (u32, u32),
    ) {
        let forward: Vec3 = camera.forward();
        let mut bytes = vec![0u8; (STRIDE * u64::from(DIGITS)) as usize];
        for (digit, at) in (0..).zip(bytes.chunks_exact_mut(STRIDE as usize)) {
            let uniform = SortUniform {
                frame: emitter.emitter.frame,
                eye: camera.position.extend(0.0).to_array(),
                forward: forward.extend(0.0).to_array(),
                range: key_range(camera),
                info: [slots, slots.div_ceil(TILE), 4 * digit, 0],
            };
            at[..std::mem::size_of::<SortUniform>()].copy_from_slice(bytemuck::bytes_of(&uniform));
        }
        queue.counted_write_buffer(&self.uniform, 0, &bytes);
        let args: [u32; 5] = [indices, 0, 0, 0, 0];
        queue.counted_write_buffer(&self.args, 0, bytemuck::cast_slice(&args));
    }
}

fn buffer(
    device: &wgpu::Device,
    label: &str,
    size: u64,
    usage: wgpu::BufferUsages,
) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size,
        usage,
        mapped_at_creation: false,
    })
}

/// One pair, which `vs_gpu` reads as unsorted.
pub(super) fn no_order(device: &wgpu::Device) -> wgpu::Buffer {
    buffer(
        device,
        "GPU Particle No Order",
        8,
        wgpu::BufferUsages::STORAGE,
    )
}

impl Renderer {
    /// Ahead of the pass that draws them.
    pub(crate) fn sort_particles(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        camera: &Camera,
        emitters: &[Sorted],
    ) {
        if emitters.is_empty() {
            return;
        }
        let pr = &mut self.particle_renderer;
        let (gpu, globals) = (&mut pr.gpu, &pr.globals_buffer);
        for (key, drawn) in emitters {
            let Some(e) = gpu.emitters.get_mut(key) else {
                continue;
            };
            if e.sort.as_ref().is_none_or(|s| s.particles != e.particles) {
                let layouts = (&gpu.sort, &gpu.draw_layout);
                e.sort = Some(EmitterSort::new(&self.device, layouts, e, globals));
            }
            if let Some(sort) = &e.sort {
                sort.upload(&self.queue, camera, e, *drawn);
            }
        }
        let mut pass = encoder.counted_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("GPU Particle Sort"),
            timestamp_writes: self.gpu_timer.compute_writes(GpuPass::ParticleSort),
        });
        for (key, (slots, _)) in emitters {
            let held = self.particle_renderer.gpu.emitters.get(key);
            if let Some(sort) = held.and_then(|e| e.sort.as_ref()) {
                sort.record(&mut pass, &self.particle_renderer.gpu.sort, *slots);
            }
        }
    }
}

impl EmitterSort {
    fn new(
        device: &wgpu::Device,
        (pipelines, draw_layout): (&SortPipelines, &wgpu::BindGroupLayout),
        e: &EmitterBuffers,
        globals: &wgpu::Buffer,
    ) -> Self {
        use wgpu::BufferUsages as U;
        let slots = u64::from(e.capacity.max(2));
        let entries = u64::from(BINS * e.capacity.div_ceil(TILE));
        let storage = U::STORAGE | U::COPY_SRC;
        let pairs = [0, 1].map(|_| buffer(device, "GPU Particle Order", 8 * slots, storage));
        let hist = buffer(device, "GPU Particle Sort Counts", 4 * entries, storage);
        let sums = 4 * entries.div_ceil(u64::from(TILE)).max(4);
        let sums = buffer(device, "GPU Particle Sort Sums", sums, storage);
        let uniform = U::UNIFORM | U::COPY_DST;
        let uniform = buffer(
            device,
            "GPU Particle Sort Uniform",
            STRIDE * u64::from(DIGITS),
            uniform,
        );
        let args = U::STORAGE | U::INDIRECT | U::COPY_DST | U::COPY_SRC;
        let args = buffer(device, "GPU Particle Draw Args", 20, args);
        let groups = [0, 1].map(|read| {
            pipelines.group(
                device,
                &uniform,
                [
                    &e.particles,
                    &pairs[read],
                    &pairs[1 - read],
                    &hist,
                    &sums,
                    &args,
                ],
            )
        });
        let draw = super::layouts::draw_group(device, draw_layout, e, globals, &pairs[0]);
        Self {
            particles: e.particles.clone(),
            order: pairs[0].clone(),
            uniform,
            args,
            groups,
            draw,
        }
    }
}
