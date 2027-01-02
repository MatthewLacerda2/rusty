//! Traces given rays through a [`BakeTree`] on the GPU, for the tests.

use glam::Vec3;
use rusty_gpu::pipelines::cache::CachedDevice as _;
use wgpu::util::DeviceExt;

use super::{layout, BakeTree, GpuBakeTree, GROUP, NONE};
use rusty_gpu::layout_entries::storage_entry;
use rusty_gpu::ops::{CountedDevice as _, CountedEncoder as _, CountedQueue as _};
use rusty_gpu::test_gpu::Gpu;

const IO: u32 = 0;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct ProbeHit {
    t: f32,
    tri: u32,
    blocked: u32,
    hidden: u32,
    left: f32,
}

/// As `lightmap::cast` answers.
pub(super) type Answer = rusty_lighting::lightmap::CastAnswer;

fn written(binding: u32, visibility: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
    let mut entry = storage_entry(binding, visibility);
    if let wgpu::BindingType::Buffer { ty, .. } = &mut entry.ty {
        *ty = wgpu::BufferBindingType::Storage { read_only: false };
    }
    entry
}

fn entry(binding: u32, b: &wgpu::Buffer) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry {
        binding,
        resource: b.as_entire_binding(),
    }
}

fn pipeline(
    device: &wgpu::Device,
    io: &wgpu::BindGroupLayout,
    tree: &wgpu::BindGroupLayout,
) -> wgpu::ComputePipeline {
    let mut shaders = rusty_gpu::shaders::ShaderRegistry::new(rusty_shadergen::engine_shader_dir());
    let module = shaders.load(device, "rt/bake_probe.wgsl", "Bake Ray Probe");
    let mut groups = vec![None; GROUP as usize + 1];
    (groups[IO as usize], groups[GROUP as usize]) = (Some(io), Some(tree));
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("Bake Ray Probe"),
        bind_group_layouts: &groups,
        immediate_size: 0,
    });
    device.cached_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("Bake Ray Probe"),
        layout: Some(&layout),
        module: &module,
        entry_point: Some("cs_rays"),
        compilation_options: Default::default(),
        cache: None,
    })
}

/// The rays' buffer and the hits' buffer, bound in one group of `io`.
fn buffers(
    device: &wgpu::Device,
    io: &wgpu::BindGroupLayout,
    rays: &[(Vec3, Vec3, f32, f32)],
) -> (wgpu::BindGroup, wgpu::Buffer) {
    let words: Vec<[f32; 8]> = (rays.iter())
        .map(|&(o, d, lo, hi)| [o.x, o.y, o.z, lo, d.x, d.y, d.z, hi])
        .collect();
    let input = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("Bake Ray Probe Rays"),
        contents: bytemuck::cast_slice(&words),
        usage: wgpu::BufferUsages::STORAGE,
    });
    let out = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Bake Ray Probe Hits"),
        size: (rays.len().max(1) * size_of::<ProbeHit>()) as u64,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    });
    let group = device.counted_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Bake Ray Probe"),
        layout: io,
        entries: &[entry(0, &input), entry(1, &out)],
    });
    (group, out)
}

pub(super) fn trace(r: &Gpu, tree: &BakeTree, rays: &[(Vec3, Vec3, f32, f32)]) -> Vec<Answer> {
    let device = &r.device;
    let stage = wgpu::ShaderStages::COMPUTE;
    let io = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Bake Ray Probe"),
        entries: &[storage_entry(0, stage), written(1, stage)],
    });
    let tree_layout = layout(device);
    let gpu = GpuBakeTree::upload(device, &tree_layout, tree).expect("fits");
    let pipeline = pipeline(device, &io, &tree_layout);
    let (group, out) = buffers(device, &io, rays);
    let mut encoder = device.create_command_encoder(&Default::default());
    {
        let mut pass = encoder.counted_compute_pass(&Default::default());
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(IO, &group, &[]);
        pass.set_bind_group(GROUP, &gpu.group, &[]);
        pass.dispatch_workgroups((rays.len() as u32).div_ceil(64), 1, 1);
    }
    r.queue.counted_submit(std::iter::once(encoder.finish()));
    let bytes = crate::probe::read((&r.device, &r.queue), &out);
    let hits: &[ProbeHit] = bytemuck::cast_slice(&bytes);
    let answer = |h: &ProbeHit| {
        let closest = (h.tri != NONE).then_some((h.tri as usize, h.t));
        (closest, h.blocked != 0, h.hidden != 0, h.left)
    };
    hits.iter().take(rays.len()).map(answer).collect()
}
