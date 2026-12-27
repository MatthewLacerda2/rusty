use crate::gpu::layout_entries::{storage_entry, uniform_entry, written_entry};
use crate::gpu::ops::CountedDevice as _;
use crate::gpu::pipelines::{lazy_compute, LazyCompute};
use crate::gpu::shaders::ShaderRegistry;

/// `particles_solid.wgsl`'s, each built on the first mesh emitter or a window's warm-up.
pub(crate) struct SolidPipelines {
    layout: wgpu::BindGroupLayout,
    list: LazyCompute,
    bounds: LazyCompute,
}

pub(crate) fn solid_layout_entries() -> [wgpu::BindGroupLayoutEntry; 5] {
    let compute = wgpu::ShaderStages::COMPUTE;
    [
        uniform_entry(0, compute),
        storage_entry(1, compute),
        written_entry(2),
        written_entry(3),
        written_entry(4),
    ]
}

impl SolidPipelines {
    pub(in super::super) fn new(device: &wgpu::Device, registry: &mut ShaderRegistry) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("GPU Particle Solid Layout"),
            entries: &solid_layout_entries(),
        });
        let shader = registry.load(device, "particles_solid.wgsl", "GPU Particle Solid Shader");
        let lazy = |label, entry| lazy_compute(device, &shader, (label, entry), Some(&[&layout]));
        Self {
            list: lazy("GPU Particle Live Slots", "cs_list"),
            bounds: lazy("GPU Particle Bounds", "cs_bounds"),
            layout,
        }
    }

    pub(in super::super) fn lazy_computes(&self) -> [&LazyCompute; 2] {
        [&self.list, &self.bounds]
    }

    /// The uniform, then the four storage buffers in binding order.
    pub(super) fn group(
        &self,
        device: &wgpu::Device,
        uniform: &wgpu::Buffer,
        [particles, slots, args, bounds]: [&wgpu::Buffer; 4],
    ) -> wgpu::BindGroup {
        let bound = [
            (0, uniform),
            (1, particles),
            (2, slots),
            (3, args),
            (4, bounds),
        ];
        device.counted_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("GPU Particle Solid Group"),
            layout: &self.layout,
            entries: &bound.map(|(binding, buffer)| wgpu::BindGroupEntry {
                binding,
                resource: buffer.as_entire_binding(),
            }),
        })
    }

    pub(super) fn run_list(
        &self,
        pass: &mut wgpu::ComputePass<'_>,
        group: &wgpu::BindGroup,
        slots: u32,
    ) {
        run(&self.list, pass, group, slots);
    }

    pub(in super::super) fn run_bounds(
        &self,
        pass: &mut wgpu::ComputePass<'_>,
        group: &wgpu::BindGroup,
        slots: u32,
    ) {
        run(&self.bounds, pass, group, slots);
    }
}

fn run(
    pipeline: &LazyCompute,
    pass: &mut wgpu::ComputePass<'_>,
    group: &wgpu::BindGroup,
    slots: u32,
) {
    pass.set_pipeline(pipeline.get());
    pass.set_bind_group(crate::gpu::ONLY_GROUP, group, &[]);
    // 64: the shader's workgroup size.
    pass.dispatch_workgroups(slots.div_ceil(64), 1, 1);
}
