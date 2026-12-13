//! `rt/bake_gather.wgsl` on the bake's device: texels with their kept streams and sums in, a
//! pass's paths added, the same records out.

use super::super::storage;
use super::dispatch::{buffer, entry, io_layout, pipeline, Bake, Io};
use super::paths::{gather_chunk, GatherParams, PathTexel};
use super::sources::Picked;
use crate::gpu::ops::{CountedDevice as _, CountedQueue as _};
use rusty_scene::lighting::settings::BakeSettings;

pub(crate) struct Gather {
    pipeline: wgpu::ComputePipeline,
    group: wgpu::BindGroup,
    params: wgpu::Buffer,
    texels: wgpu::Buffer,
    staging: wgpu::Buffer,
    base: GatherParams,
    pub chunk: usize,
}

impl Gather {
    /// Sized for chunks of texels tracing `settings.samples_per_pass` paths each, at most.
    pub fn new(bake: &Bake, settings: &BakeSettings, picked: &Picked) -> Self {
        use wgpu::BufferUsages as U;
        let device = &bake.device;
        let per_pass = settings.samples_per_pass.clamp(1, settings.samples.max(1));
        let chunk = gather_chunk(per_pass, settings.bounces);
        let bytes = (chunk * size_of::<PathTexel>()) as u64;
        let params = buffer(
            device,
            "Bake Gather Params",
            size_of::<GatherParams>() as u64,
            U::UNIFORM | U::COPY_DST,
        );
        let texels = buffer(
            device,
            "Bake Gather Texels",
            bytes,
            U::STORAGE | U::COPY_DST | U::COPY_SRC,
        );
        let staging = buffer(device, "Bake Gather Read", bytes, U::MAP_READ | U::COPY_DST);
        let lamps = storage(device, "Bake Gather Lamps", &picked.lamps);
        let emitters = storage(device, "Bake Gather Emitters", &picked.emitters);
        let tris = storage(device, "Bake Gather Emitter Triangles", &picked.tris);
        let sources = wgpu::util::DeviceExt::create_buffer_init(
            device,
            &wgpu::util::BufferInitDescriptor {
                label: Some("Bake Gather Sources"),
                contents: bytemuck::bytes_of(&picked.sources),
                usage: U::UNIFORM,
            },
        );
        let kinds = [
            Io::Uniform,
            Io::Write,
            Io::Read,
            Io::Read,
            Io::Read,
            Io::Uniform,
        ];
        let io = io_layout(device, "Bake Gather", &kinds);
        let group = device.counted_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Bake Gather"),
            layout: &io,
            entries: &[
                entry(0, &params),
                entry(1, &texels),
                entry(2, &lamps),
                entry(3, &emitters),
                entry(4, &tris),
                entry(5, &sources),
            ],
        });
        let shader = ("rt/bake_gather.wgsl", "cs_gather", "Bake Gather");
        Self {
            pipeline: pipeline(device, (&io, &bake.tree_layout), shader),
            group,
            params,
            texels,
            staging,
            base: GatherParams::of(settings),
            chunk,
        }
    }

    /// Adds each texel's `paths` to it, in place; `None` once `cancelled` says so between chunks,
    /// leaving the rest as they were.
    pub fn trace(
        &self,
        bake: &Bake,
        texels: &mut [PathTexel],
        cancelled: &dyn Fn() -> bool,
    ) -> Result<Option<()>, String> {
        for part in texels.chunks_mut(self.chunk) {
            if cancelled() {
                return Ok(None);
            }
            let params = GatherParams {
                count: part.len() as u32,
                ..self.base
            };
            let queue = &bake.queue;
            queue.counted_write_buffer(&self.params, 0, bytemuck::bytes_of(&params));
            queue.counted_write_buffer(&self.texels, 0, bytemuck::cast_slice(part));
            let bytes = (part.len() * size_of::<PathTexel>()) as u64;
            let traced: Vec<PathTexel> = bake.run(
                (&self.pipeline, &self.group),
                part.len() as u32,
                (&self.texels, &self.staging),
                bytes,
            )?;
            part.copy_from_slice(&traced);
        }
        Ok(Some(()))
    }
}
