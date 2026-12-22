//! `rt/bake_gather.wgsl` on the bake's device: texels with their kept streams and sums in, a
//! pass's paths added, the same records out.

use super::super::storage;

use wgpu::util::DeviceExt as _;

use super::chunk::Chunk;
use super::dispatch::{bind, buffer, io_layout, pipeline, uniform, Bake, Io};
use super::packing::MAX_CHUNK;
use super::sources::Picked;
use crate::gpu::ops::CountedQueue as _;
use paths::{settings_chunk, GatherParams, PathTexel};
use rusty_scene::lighting::settings::BakeSettings;

pub(super) mod paths;

pub(crate) struct Gather {
    pipeline: wgpu::ComputePipeline,
    group: wgpu::BindGroup,
    params: wgpu::Buffer,
    texels: wgpu::Buffer,
    staging: wgpu::Buffer,
    base: GatherParams,
    pub chunk: Chunk,
}

impl Gather {
    pub fn new(bake: &Bake, settings: &BakeSettings, picked: &Picked) -> Self {
        use wgpu::BufferUsages as U;
        let device = &bake.device;
        let bytes = (MAX_CHUNK * size_of::<PathTexel>()) as u64;
        let params = uniform::<GatherParams>(device, "Bake Gather Params");
        let rw = U::STORAGE | U::COPY_DST | U::COPY_SRC;
        let texels = buffer(device, "Bake Gather Texels", bytes, rw);
        let staging = buffer(device, "Bake Gather Read", bytes, U::MAP_READ | U::COPY_DST);
        let lamps = storage(device, "Bake Gather Lamps", &picked.lamps);
        let emitters = storage(device, "Bake Gather Emitters", &picked.emitters);
        let tris = storage(device, "Bake Gather Emitter Triangles", &picked.tris);
        let sources = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Bake Gather Sources"),
            contents: bytemuck::bytes_of(&picked.sources),
            usage: U::UNIFORM,
        });
        let (r, u) = (Io::Read, Io::Uniform);
        let io = io_layout(device, "Bake Gather", &[u, Io::Write, r, r, r, u]);
        let all = [&params, &texels, &lamps, &emitters, &tris, &sources];
        let group = bind(device, (&io, "Bake Gather"), &all);
        let shader = ("rt/bake_gather.wgsl", "cs_gather", "Bake Gather");
        Self {
            pipeline: pipeline(device, (&io, &bake.tree_layout), shader),
            group,
            params,
            texels,
            staging,
            base: GatherParams::of(settings),
            chunk: Chunk::new(settings_chunk(settings)),
        }
    }

    /// Adds each texel's `paths` to it, in place; `None` once `cancelled` says so between chunks,
    /// leaving the rest as they were.
    pub fn trace(
        &mut self,
        bake: &Bake,
        texels: &mut [PathTexel],
        cancelled: &dyn Fn() -> bool,
    ) -> Result<Option<()>, String> {
        let mut rest = texels;
        while !rest.is_empty() {
            let (part, after) = rest.split_at_mut(self.chunk.texels().min(rest.len()));
            rest = after;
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
            let bytes = size_of_val(part) as u64;
            let (traced, took): (Vec<PathTexel>, _) = bake.run(
                (&self.pipeline, &self.group),
                part.len() as u32,
                (&self.texels, &self.staging),
                bytes,
            )?;
            self.chunk.took(part.len(), took);
            part.copy_from_slice(&traced);
        }
        Ok(Some(()))
    }
}
