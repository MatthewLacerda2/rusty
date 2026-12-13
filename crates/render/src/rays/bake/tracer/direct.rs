//! `rt/bake_direct.wgsl` on the bake's device: texels in, their direct half out.

use super::super::storage;
use super::dispatch::{buffer, entry, io_layout, pipeline, Bake, Io};
use super::lamps::Lamp;
use super::packing::{chunk, params, Lit, Params, Texel};
use crate::gpu::ops::{CountedDevice as _, CountedQueue as _};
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
        let out_bytes = (chunk * size_of::<Lit>()) as u64;
        let params = buffer(
            device,
            "Bake Direct Params",
            size_of::<Params>() as u64,
            U::UNIFORM | U::COPY_DST,
        );
        let texel_bytes = (chunk * size_of::<Texel>()) as u64;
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
        let io = io_layout(
            device,
            "Bake Direct",
            &[Io::Uniform, Io::Read, Io::Read, Io::Write],
        );
        let group = device.counted_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Bake Direct"),
            layout: &io,
            entries: &[
                entry(0, &params),
                entry(1, &texels),
                entry(2, &lamps),
                entry(3, &out),
            ],
        });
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
        for part in texels.chunks(self.chunk) {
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
            let lit: Vec<Lit> = bake.run(
                (&self.pipeline, &self.group),
                part.len() as u32,
                (&self.out, &self.staging),
                bytes,
            )?;
            light.extend(lit.iter().map(Lit::light));
        }
        Ok(Some(light))
    }
}
