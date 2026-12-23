//! `rt/bake_direct.wgsl` on the bake's device: texels in, their direct half out.

use super::super::storage;
use super::chunk::Chunk;
use super::dispatch::{bind, buffer, io_layout, pipeline, uniform, Bake, Io};
use super::lamps::Lamp;
use super::packing::{chunk, params, Lit, Params, Texel, MAX_CHUNK};
use crate::gpu::ops::CountedQueue as _;
use rusty_lighting::lightmap::{BakeScene, TexelLight};
use rusty_scene::lighting::settings::BakeSettings;

pub(crate) struct Direct {
    pipeline: wgpu::ComputePipeline,
    group: wgpu::BindGroup,
    params: wgpu::Buffer,
    texels: wgpu::Buffer,
    out: wgpu::Buffer,
    staging: wgpu::Buffer,
    base: Params,
    /// Its first chunk; the rest are timed.
    pub chunk: usize,
}

impl Direct {
    pub fn new(
        bake: &Bake,
        (scene, settings): (&BakeScene, &BakeSettings),
        lamps: &[Lamp],
    ) -> Self {
        use wgpu::BufferUsages as U;
        let device = &bake.device;
        let base = params(scene, settings);
        let chunk = chunk(lamps, base.strata);
        let out_bytes = (MAX_CHUNK * size_of::<Lit>()) as u64;
        let params = uniform::<Params>(device, "Bake Direct Params");
        let texel_bytes = (MAX_CHUNK * size_of::<Texel>()) as u64;
        let texels = buffer(
            device,
            "Bake Direct Texels",
            texel_bytes,
            U::STORAGE | U::COPY_DST,
        );
        let lamps = storage(device, "Bake Direct Lamps", lamps);
        let out = buffer(
            device,
            "Bake Direct Light",
            out_bytes,
            U::STORAGE | U::COPY_SRC,
        );
        let staging = buffer(
            device,
            "Bake Direct Read",
            out_bytes,
            U::MAP_READ | U::COPY_DST,
        );
        let (r, u) = (Io::Read, Io::Uniform);
        let io = io_layout(device, "Bake Direct", &[u, r, r, Io::Write]);
        let group = bind(
            device,
            (&io, "Bake Direct"),
            &[&params, &texels, &lamps, &out],
        );
        let shader = ("rt/bake_direct.wgsl", "cs_direct", "Bake Direct");
        Self {
            pipeline: pipeline(device, (&io, &bake.tree_layout), shader),
            group,
            params,
            texels,
            out,
            staging,
            base,
            chunk,
        }
    }

    /// Each texel's direct half, in order; `None` once `cancelled` says so between chunks.
    pub fn trace(
        &self,
        bake: &Bake,
        texels: &[Texel],
        cancelled: &dyn Fn() -> bool,
    ) -> Result<Option<Vec<TexelLight>>, String> {
        let mut light = Vec::with_capacity(texels.len());
        let mut chunk = Chunk::new(self.chunk);
        let mut rest = texels;
        while !rest.is_empty() {
            let (part, after) = rest.split_at(chunk.texels().min(rest.len()));
            rest = after;
            if cancelled() {
                return Ok(None);
            }
            let params = Params {
                count: part.len() as u32,
                ..self.base
            };
            let queue = &bake.queue;
            queue.counted_write_buffer(&self.params, 0, bytemuck::bytes_of(&params));
            queue.counted_write_buffer(&self.texels, 0, bytemuck::cast_slice(part));
            let bytes = (part.len() * size_of::<Lit>()) as u64;
            let (lit, took): (Vec<Lit>, _) = bake.run(
                (&self.pipeline, &self.group),
                part.len() as u32,
                (&self.out, &self.staging),
                bytes,
            )?;
            chunk.took(part.len(), took);
            light.extend(lit.iter().map(Lit::light));
        }
        Ok(Some(light))
    }
}
