use super::emitter::EmitterBuffers;
use crate::gpu::layout_entries::{storage_entry, uniform_entry, writable_storage_entry};
use crate::gpu::ops::CountedDevice as _;

impl EmitterBuffers {
    fn step_entries(&self) -> [wgpu::BindGroupEntry<'_>; 5] {
        let buffers = [
            &self.uniform,
            &self.particles,
            &self.lut,
            &self.dts,
            &self.births,
        ];
        let mut binding = 0;
        buffers.map(|buffer| {
            binding += 1;
            wgpu::BindGroupEntry {
                binding,
                resource: buffer.as_entire_binding(),
            }
        })
    }
}

pub(super) fn groups_of(
    device: &wgpu::Device,
    layouts: (&wgpu::BindGroupLayout, &wgpu::BindGroupLayout),
    e: &EmitterBuffers,
    (globals, order): (&wgpu::Buffer, &wgpu::Buffer),
) -> (wgpu::BindGroup, wgpu::BindGroup) {
    let step = device.counted_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("GPU Particle Step Group"),
        layout: layouts.0,
        entries: &e.step_entries(),
    });
    (step, draw_group(device, layouts.1, e, globals, order))
}

/// `order` is the emitter's sorted pairs, or `sort::no_order`.
pub(super) fn draw_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    e: &EmitterBuffers,
    globals: &wgpu::Buffer,
    order: &wgpu::Buffer,
) -> wgpu::BindGroup {
    // The step group's first three, again as the draw group's 1 to 3.
    let [emitter, particles, lut, ..] = e.step_entries();
    device.counted_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("GPU Particle Draw Group"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: globals.as_entire_binding(),
            },
            emitter,
            particles,
            lut,
            wgpu::BindGroupEntry {
                binding: 4,
                resource: order.as_entire_binding(),
            },
        ],
    })
}

pub(super) fn layouts(device: &wgpu::Device) -> (wgpu::BindGroupLayout, wgpu::BindGroupLayout) {
    let step_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("GPU Particle Step Layout"),
        entries: &step_layout_entries(),
    });
    let draw_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("GPU Particle Draw Layout"),
        entries: &draw_layout_entries(),
    });
    (step_layout, draw_layout)
}

pub(crate) fn step_layout_entries() -> [wgpu::BindGroupLayoutEntry; 5] {
    let compute = wgpu::ShaderStages::COMPUTE;
    [
        uniform_entry(1, compute),
        writable_storage_entry(2, compute),
        storage_entry(3, compute),
        storage_entry(4, compute),
        storage_entry(5, compute),
    ]
}

pub(crate) fn draw_layout_entries() -> [wgpu::BindGroupLayoutEntry; 5] {
    let vertex = wgpu::ShaderStages::VERTEX;
    [
        uniform_entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT),
        uniform_entry(1, vertex),
        storage_entry(2, vertex),
        storage_entry(3, vertex),
        storage_entry(4, vertex),
    ]
}
