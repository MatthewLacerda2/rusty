use super::emitter::EmitterBuffers;
use crate::gpu::layout_entries::{storage_entry, uniform_entry, writable_storage_entry};
use crate::gpu::ops::CountedDevice as _;

pub(super) fn groups_of(
    device: &wgpu::Device,
    layouts: (&wgpu::BindGroupLayout, &wgpu::BindGroupLayout),
    e: &EmitterBuffers,
    globals: &wgpu::Buffer,
) -> (wgpu::BindGroup, wgpu::BindGroup) {
    let step = device.counted_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("GPU Particle Step Group"),
        layout: layouts.0,
        entries: &e.step_entries(),
    });
    // The step group's first three, again as the draw group's 1 to 3.
    let [emitter, particles, lut, ..] = e.step_entries();
    let draw = device.counted_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("GPU Particle Draw Group"),
        layout: layouts.1,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: globals.as_entire_binding(),
            },
            emitter,
            particles,
            lut,
        ],
    });
    (step, draw)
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

pub(crate) fn draw_layout_entries() -> [wgpu::BindGroupLayoutEntry; 4] {
    let vertex = wgpu::ShaderStages::VERTEX;
    [
        uniform_entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT),
        uniform_entry(1, vertex),
        storage_entry(2, vertex),
        storage_entry(3, vertex),
    ]
}
