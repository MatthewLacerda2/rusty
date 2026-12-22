use super::gpu::Gpu;
use super::hardware::{Path, Structures, BOUND};
use crate::gpu::layout_entries::{storage_entry, uniform_entry};
use crate::gpu::ops::CountedDevice as _;

const STAGES: wgpu::ShaderStages = wgpu::ShaderStages::COMPUTE.union(wgpu::ShaderStages::FRAGMENT);

/// `rt::trace`'s group: the header, then the nodes, triangles, UVs, instances and faces,
/// then under [`Path::Hardware`] the statics' structure and the movers'.
pub(crate) fn layout(device: &wgpu::Device, path: Path) -> wgpu::BindGroupLayout {
    let mut entries = vec![uniform_entry(0, STAGES)];
    entries.extend((1..6).map(|b| storage_entry(b, STAGES)));
    if path == Path::Hardware {
        entries.extend((6..6 + BOUND).map(|binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: STAGES,
            ty: wgpu::BindingType::AccelerationStructure {
                vertex_return: false,
            },
            count: None,
        }));
    }
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Ray Tree"),
        entries: &entries,
    })
}

pub(super) fn path_of(hardware: Option<&Structures>) -> Path {
    hardware.map_or(Path::Shader, |_| Path::Hardware)
}

pub(super) fn groups(
    (device, _, support): Gpu,
    (header, moving_header): (&wgpu::Buffer, &wgpu::Buffer),
    storage: [&wgpu::Buffer; 5],
    hardware: Option<&Structures>,
) -> (wgpu::BindGroup, wgpu::BindGroup) {
    let layout = support.layout(device, path_of(hardware));
    let group = |label, header: &wgpu::Buffer| {
        let buffers = std::iter::once(header).chain(storage);
        let tops = hardware.iter().flat_map(|h| &h.tops);
        let entries: Vec<wgpu::BindGroupEntry> = (buffers.map(|b| b.as_entire_binding()))
            .chain(tops.map(wgpu::Tlas::as_binding))
            .zip(0..)
            .map(|(resource, binding)| wgpu::BindGroupEntry { binding, resource })
            .collect();
        device.counted_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(label),
            layout,
            entries: &entries,
        })
    };
    (
        group("Ray Tree", header),
        group("Ray Tree With Moving", moving_header),
    )
}
