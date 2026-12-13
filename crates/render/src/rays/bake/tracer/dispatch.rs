//! `rt/bake_direct.wgsl` on the bake's device: texels in, their direct half out, a chunk a
//! submission, each read back before the next is sent.
use wgpu::util::DeviceExt;

use super::super::{layout as tree_layout, BakeTree, GpuBakeTree, GROUP};
use super::lamps::Lamp;
use super::packing::{chunk, params, Lit, Params, Texel, WORKGROUP};
use crate::gpu::layout_entries::{storage_entry, uniform_entry};
use crate::gpu::ops::{CountedDevice as _, CountedEncoder as _, CountedQueue as _};
use rusty_lighting::lightmap::{BakeScene, TexelLight};
use rusty_scene::lighting::settings::BakeSettings;

const IO: u32 = 0;

pub(crate) struct Direct {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::ComputePipeline,
    tree: GpuBakeTree,
    group: wgpu::BindGroup,
    params: wgpu::Buffer,
    texels: wgpu::Buffer,
    out: wgpu::Buffer,
    staging: wgpu::Buffer,
    base: Params,
    pub chunk: usize,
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

fn entry(binding: u32, b: &wgpu::Buffer) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry {
        binding,
        resource: b.as_entire_binding(),
    }
}

fn io_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    let stage = wgpu::ShaderStages::COMPUTE;
    let mut out = storage_entry(3, stage);
    if let wgpu::BindingType::Buffer { ty, .. } = &mut out.ty {
        *ty = wgpu::BufferBindingType::Storage { read_only: false };
    }
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Bake Direct"),
        entries: &[
            uniform_entry(0, stage),
            storage_entry(1, stage),
            storage_entry(2, stage),
            out,
        ],
    })
}

fn pipeline(
    device: &wgpu::Device,
    io: &wgpu::BindGroupLayout,
    tree: &wgpu::BindGroupLayout,
) -> wgpu::ComputePipeline {
    let mut shaders =
        crate::gpu::shaders::ShaderRegistry::new(rusty_shadergen::engine_shader_dir());
    let module = shaders.load(device, "rt/bake_direct.wgsl", "Bake Direct");
    let mut groups = vec![None; GROUP as usize + 1];
    (groups[IO as usize], groups[GROUP as usize]) = (Some(io), Some(tree));
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("Bake Direct"),
        bind_group_layouts: &groups,
        immediate_size: 0,
    });
    device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("Bake Direct"),
        layout: Some(&layout),
        module: &module,
        entry_point: Some("cs_direct"),
        compilation_options: Default::default(),
        cache: None,
    })
}

struct Buffers {
    params: wgpu::Buffer,
    texels: wgpu::Buffer,
    lamps: wgpu::Buffer,
    out: wgpu::Buffer,
    staging: wgpu::Buffer,
}

impl Buffers {
    /// Sized for `chunk` texels a submission.
    fn new(device: &wgpu::Device, chunk: usize, lamps: &[Lamp]) -> Self {
        use wgpu::BufferUsages as U;
        let one = [Lamp::default()];
        let lamps = if lamps.is_empty() { &one[..] } else { lamps };
        let out_bytes = (chunk * size_of::<Lit>()) as u64;
        let texel_bytes = (chunk * size_of::<Texel>()) as u64;
        let params_bytes = size_of::<Params>() as u64;
        Self {
            params: buffer(
                device,
                "Bake Direct Params",
                params_bytes,
                U::UNIFORM | U::COPY_DST,
            ),
            texels: buffer(
                device,
                "Bake Direct Texels",
                texel_bytes,
                U::STORAGE | U::COPY_DST,
            ),
            lamps: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Bake Direct Lamps"),
                contents: bytemuck::cast_slice(lamps),
                usage: U::STORAGE,
            }),
            out: buffer(
                device,
                "Bake Direct Light",
                out_bytes,
                U::STORAGE | U::COPY_SRC,
            ),
            staging: buffer(
                device,
                "Bake Direct Read",
                out_bytes,
                U::MAP_READ | U::COPY_DST,
            ),
        }
    }
}

impl Direct {
    /// The tree too large for the device is refused with its buffer, size and limit.
    pub fn new(
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        scene: &BakeScene,
        settings: &BakeSettings,
    ) -> Result<Self, String> {
        let tree_layout = tree_layout(device);
        let tree = GpuBakeTree::upload(device, &tree_layout, &BakeTree::build(scene)).map_err(
            |(name, bytes, limit)| {
                format!("the bake's {name} take {bytes} bytes, past the GPU's {limit}")
            },
        )?;
        let base = params(scene, settings);
        let lamps: Vec<Lamp> = scene.lights.iter().map(Lamp::of).collect();
        let chunk = chunk(&lamps, base.strata);
        let Buffers {
            params,
            texels,
            lamps,
            out,
            staging,
        } = Buffers::new(device, chunk, &lamps);
        let io = io_layout(device);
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
        Ok(Self {
            pipeline: pipeline(device, &io, &tree_layout),
            device: device.clone(),
            queue: queue.clone(),
            tree,
            group,
            params,
            texels,
            out,
            staging,
            base,
            chunk,
        })
    }

    /// Each texel's direct half, in order; `None` once `cancelled` says so between chunks.
    pub fn trace(
        &self,
        texels: &[Texel],
        cancelled: &dyn Fn() -> bool,
    ) -> Result<Option<Vec<TexelLight>>, String> {
        let mut light = Vec::with_capacity(texels.len());
        for part in texels.chunks(self.chunk) {
            if cancelled() {
                return Ok(None);
            }
            light.extend(self.trace_chunk(part)?.iter().map(Lit::light));
        }
        Ok(Some(light))
    }

    fn trace_chunk(&self, part: &[Texel]) -> Result<Vec<Lit>, String> {
        let params = Params {
            count: part.len() as u32,
            ..self.base
        };
        self.queue
            .counted_write_buffer(&self.params, 0, bytemuck::bytes_of(&params));
        self.queue
            .counted_write_buffer(&self.texels, 0, bytemuck::cast_slice(part));
        let bytes = (part.len() * size_of::<Lit>()) as u64;
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.counted_compute_pass(&Default::default());
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(IO, &self.group, &[]);
            pass.set_bind_group(GROUP, &self.tree.group, &[]);
            pass.dispatch_workgroups((part.len() as u32).div_ceil(WORKGROUP), 1, 1);
        }
        encoder.counted_copy_buffer_to_buffer((&self.out, 0), (&self.staging, 0), bytes);
        self.queue.counted_submit(std::iter::once(encoder.finish()));
        let slice = self.staging.slice(..bytes);
        let (send, receive) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |r| {
            let _ = send.send(r);
        });
        (self.device.poll(wgpu::PollType::wait_indefinitely()))
            .map_err(|e| format!("the GPU stopped answering: {e}"))?;
        (receive.recv().map_err(|e| e.to_string())?)
            .map_err(|e| format!("the bake's light could not be read back: {e}"))?;
        let lit = {
            let mapped = slice.get_mapped_range().map_err(|e| format!("{e:?}"))?;
            bytemuck::cast_slice::<u8, Lit>(&mapped).to_vec()
        };
        self.staging.unmap();
        Ok(lit)
    }
}
