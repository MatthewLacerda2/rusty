use std::num::NonZeroU64;

use super::SortUniform;
use crate::gpu::layout_entries::{dynamic_uniform_entry, storage_entry, written_entry};
use crate::gpu::ops::CountedDevice as _;
use crate::gpu::pipelines::cache::CachedDevice as _;
use crate::gpu::pipelines::LazyCompute;
use crate::gpu::shaders::ShaderRegistry;

/// `particles_sort.wgsl`'s only group.
const SORT: u32 = 0;

#[derive(Clone, Copy)]
pub(super) enum Stage {
    Keys,
    Count,
    ScanBlocks,
    ScanSums,
    AddSums,
    Scatter,
}

/// In `Stage`'s order.
const ENTRIES: [&str; 6] = [
    "cs_keys",
    "cs_count",
    "cs_scan_blocks",
    "cs_scan_sums",
    "cs_add_sums",
    "cs_scatter",
];

/// Built on the first sort, or a window's warm-up.
pub(crate) struct SortPipelines {
    layout: wgpu::BindGroupLayout,
    stages: [LazyCompute; 6],
}

pub(crate) fn sort_layout_entries() -> [wgpu::BindGroupLayoutEntry; 7] {
    let compute = wgpu::ShaderStages::COMPUTE;
    let size = std::mem::size_of::<SortUniform>() as u64;
    [
        dynamic_uniform_entry(0, compute, size),
        storage_entry(1, compute),
        storage_entry(2, compute),
        written_entry(3),
        written_entry(4),
        written_entry(5),
        written_entry(6),
    ]
}

impl SortPipelines {
    pub(in super::super) fn new(device: &wgpu::Device, registry: &mut ShaderRegistry) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("GPU Particle Sort Layout"),
            entries: &sort_layout_entries(),
        });
        let shader = registry.load(device, "particles_sort.wgsl", "GPU Particle Sort Shader");
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("GPU Particle Sort Pipeline Layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let stages = ENTRIES.map(|entry| {
            let (shader, layout) = (shader.clone(), pipeline_layout.clone());
            LazyCompute::new(device, move |device| {
                device.cached_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                    label: Some(entry),
                    layout: Some(&layout),
                    module: &shader,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    cache: None,
                })
            })
        });
        Self { layout, stages }
    }

    pub(in super::super) fn lazy_computes(&self) -> &[LazyCompute] {
        &self.stages
    }

    /// The uniform, then bindings 1 to 6 in order.
    pub(super) fn group(
        &self,
        device: &wgpu::Device,
        uniform: &wgpu::Buffer,
        storage: [&wgpu::Buffer; 6],
    ) -> wgpu::BindGroup {
        let first = wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer: uniform,
                offset: 0,
                size: NonZeroU64::new(std::mem::size_of::<SortUniform>() as u64),
            }),
        };
        let rest = (1..)
            .zip(storage)
            .map(|(binding, buffer)| wgpu::BindGroupEntry {
                binding,
                resource: buffer.as_entire_binding(),
            });
        device.counted_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("GPU Particle Sort Group"),
            layout: &self.layout,
            entries: &std::iter::once(first).chain(rest).collect::<Vec<_>>(),
        })
    }

    pub(super) fn run(
        &self,
        pass: &mut wgpu::ComputePass<'_>,
        stage: Stage,
        (group, offset): (&wgpu::BindGroup, u32),
        groups: u32,
    ) {
        pass.set_pipeline(self.stages[stage as usize].get());
        pass.set_bind_group(SORT, group, &[offset]);
        pass.dispatch_workgroups(groups, 1, 1);
    }
}
