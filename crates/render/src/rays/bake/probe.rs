//! Traces given rays through a [`BakeTree`] on the GPU, for the tests.

use glam::Vec3;
use wgpu::util::DeviceExt;

use super::{layout, BakeTree, GpuBakeTree, GROUP, NONE};
use crate::gpu::layout_entries::storage_entry;
use crate::gpu::ops::{CountedDevice as _, CountedEncoder as _, CountedQueue as _};
use crate::Renderer;

const IO: u32 = 0;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct ProbeHit {
    t: f32,
    tri: u32,
    blocked: u32,
    hidden: u32,
}

/// Per ray (origin, direction, `t_min`, `t_max`): the closest seen triangle (in
/// `lightmap::triangles`' order) and its distance, and whether a blocking and a seen one are in
/// the way, as `lightmap::cast` answers.
pub(super) type Answer = (Option<(usize, f32)>, bool, bool);

fn written(binding: u32, visibility: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
    let mut entry = storage_entry(binding, visibility);
    if let wgpu::BindingType::Buffer { ty, .. } = &mut entry.ty {
        *ty = wgpu::BufferBindingType::Storage { read_only: false };
    }
    entry
}

pub(super) fn trace(r: &Renderer, tree: &BakeTree, rays: &[(Vec3, Vec3, f32, f32)]) -> Vec<Answer> {
    let device = &r.device;
    let stage = wgpu::ShaderStages::COMPUTE;
    let io = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Bake Ray Probe"),
        entries: &[storage_entry(0, stage), written(1, stage)],
    });
    let tree_layout = layout(device);
    let gpu = GpuBakeTree::upload(device, &tree_layout, tree).expect("fits");
    let mut shaders =
        crate::gpu::shaders::ShaderRegistry::new(rusty_shadergen::engine_shader_dir());
    let module = shaders.load(device, "rt/bake_probe.wgsl", "Bake Ray Probe");
    let mut groups = vec![None; GROUP as usize + 1];
    (groups[IO as usize], groups[GROUP as usize]) = (Some(&io), Some(&tree_layout));
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("Bake Ray Probe"),
        bind_group_layouts: &groups,
        immediate_size: 0,
    });
    let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("Bake Ray Probe"),
        layout: Some(&pipeline_layout),
        module: &module,
        entry_point: Some("cs_rays"),
        compilation_options: Default::default(),
        cache: None,
    });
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
        layout: &io,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: input.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: out.as_entire_binding(),
            },
        ],
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    {
        let mut pass = encoder.counted_compute_pass(&Default::default());
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(IO, &group, &[]);
        pass.set_bind_group(GROUP, &gpu.group, &[]);
        pass.dispatch_workgroups((rays.len() as u32).div_ceil(64), 1, 1);
    }
    r.queue.counted_submit(std::iter::once(encoder.finish()));
    let bytes = super::super::probe::read(r, &out);
    let hits: &[ProbeHit] = bytemuck::cast_slice(&bytes);
    let answer = |h: &ProbeHit| {
        let closest = (h.tri != NONE).then_some((h.tri as usize, h.t));
        (closest, h.blocked != 0, h.hidden != 0)
    };
    hits.iter().take(rays.len()).map(answer).collect()
}
