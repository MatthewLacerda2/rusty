//! The tree's buffers, uploaded whole with room; `place.rs` writes them after.

use wgpu::util::DeviceExt;

use super::build::Node;
use super::mesh::{Tri, TriUv};
use super::top::{Bases, Header, Instance, Layout, Packed, Roots, NONE};
use crate::gpu::layout_entries::{storage_entry, uniform_entry};
use crate::gpu::ops::CountedDevice as _;

const STAGES: wgpu::ShaderStages = wgpu::ShaderStages::COMPUTE.union(wgpu::ShaderStages::FRAGMENT);
const WRITTEN: wgpu::BufferUsages = wgpu::BufferUsages::UNIFORM.union(wgpu::BufferUsages::COPY_DST);
#[cfg(not(test))]
const HEADER_USAGE: wgpu::BufferUsages = WRITTEN;
#[cfg(test)]
const HEADER_USAGE: wgpu::BufferUsages = WRITTEN.union(wgpu::BufferUsages::COPY_SRC);
pub(super) const STORAGE: wgpu::BufferUsages = wgpu::BufferUsages::STORAGE
    .union(wgpu::BufferUsages::COPY_DST)
    .union(wgpu::BufferUsages::COPY_SRC);
pub(super) const NODE: u64 = std::mem::size_of::<Node>() as u64;

/// `rt::trace`'s group: the header, then the nodes, triangles, UVs, instances and faces.
pub(crate) fn layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    let mut entries = vec![uniform_entry(0, STAGES)];
    entries.extend((1..6).map(|b| storage_entry(b, STAGES)));
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Ray Tree"),
        entries: &entries,
    })
}

/// `group` walks the static top alone, `moving_group` both. Nodes: mesh trees, the static
/// top's slot, movers' mesh trees, the moving top.
pub(super) struct GpuTree {
    pub(super) header: wgpu::Buffer,
    pub(super) moving_header: wgpu::Buffer,
    pub(super) nodes: wgpu::Buffer,
    pub(super) tris: wgpu::Buffer,
    pub(super) uvs: wgpu::Buffer,
    pub(super) instances: wgpu::Buffer,
    pub(super) faces: wgpu::Buffer,
    pub(super) group: wgpu::BindGroup,
    pub(super) moving_group: wgpu::BindGroup,
    pub(super) header_value: Header,
    pub(super) roots: Roots,
    /// First node, end.
    pub(super) slot: (u32, u32),
    /// The moving top's start.
    pub(super) after: Bases,
    pub(super) tris_used: u32,
    pub(super) moving_written: bool,
}

/// The first buffer past the device's limit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Refused {
    pub buffer: &'static str,
    pub bytes: u64,
    pub limit: u64,
}

#[cfg(test)]
thread_local! {
    pub(super) static LIMIT: std::cell::Cell<Option<u64>> = const { std::cell::Cell::new(None) };
    pub(super) static TRI_ROOM: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
}

/// The lesser of the device's binding and buffer limits.
pub(super) fn limit(device: &wgpu::Device) -> u64 {
    #[cfg(test)]
    if let Some(limit) = LIMIT.get() {
        return limit;
    }
    let limits = device.limits();
    limits
        .max_storage_buffer_binding_size
        .min(limits.max_buffer_size)
}

fn tri_room() -> usize {
    #[cfg(test)]
    if let Some(room) = TRI_ROOM.get() {
        return room;
    }
    4096
}

pub(super) fn fits(device: &wgpu::Device, sizes: &[(&'static str, u64)]) -> Result<(), Refused> {
    let limit = limit(device);
    match sizes.iter().find(|(_, bytes)| *bytes > limit) {
        Some(&(buffer, bytes)) => Err(Refused {
            buffer,
            bytes,
            limit,
        }),
        None => Ok(()),
    }
}

fn bytes<T>(items: usize) -> u64 {
    (items.max(1) * std::mem::size_of::<T>()) as u64
}

pub(super) type Gpu<'a> = (&'a wgpu::Device, &'a wgpu::Queue, &'a wgpu::BindGroupLayout);

/// Items past the packing.
#[derive(Clone, Copy, Debug, Default)]
struct Room {
    nodes: usize,
    tris: usize,
    instances: usize,
    faces: usize,
}

impl Room {
    fn of(p: &Packed, at: Layout) -> Self {
        let moving = p.instances.len() - at.moving.instance as usize;
        let faces = p.faces.len() - at.moving.face as usize;
        let tris = tri_room();
        Self {
            nodes: p.instances.len() * 2 + moving * 2 + tris * 2 + 64,
            tris,
            instances: moving * 2 + 16,
            faces: faces * 2 + 64,
        }
    }
}

fn buffer<T: bytemuck::Pod>(
    device: &wgpu::Device,
    label: &str,
    items: &[T],
    room: usize,
) -> wgpu::Buffer {
    let mut all = items.to_vec();
    all.resize(
        items.len() + room.max(usize::from(items.is_empty())),
        T::zeroed(),
    );
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some(label),
        contents: bytemuck::cast_slice(&all),
        usage: STORAGE,
    })
}

fn header_buffer(device: &wgpu::Device, label: &str, header: Header) -> wgpu::Buffer {
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some(label),
        contents: bytemuck::bytes_of(&header),
        usage: HEADER_USAGE,
    })
}

fn statics(header: Header) -> Header {
    Header {
        moving: NONE,
        ..header
    }
}

impl GpuTree {
    /// Refused whole past the limit.
    pub(super) fn whole(
        gpu: Gpu,
        p: &Packed,
        (at, roots): (Layout, Roots),
    ) -> Result<Self, Refused> {
        let device = gpu.0;
        let room = Room::of(p, at);
        let sizes = [
            ("nodes", bytes::<Node>(p.nodes.len() + room.nodes)),
            ("triangles", bytes::<Tri>(p.tris.len() + room.tris)),
            ("UVs", bytes::<TriUv>(p.uvs.len() + room.tris)),
            (
                "instances",
                bytes::<Instance>(p.instances.len() + room.instances),
            ),
            ("faces", bytes::<u32>(p.faces.len() + room.faces)),
        ];
        fits(device, &sizes)?;
        Ok(Self::upload(gpu, p, (at, room), roots))
    }

    /// Bound in place of a refused tree.
    pub(super) fn empty(gpu: Gpu) -> Self {
        let at = (Layout::default(), Room::default());
        Self::upload(gpu, &Packed::empty(), at, Roots::new())
    }

    fn upload(gpu: Gpu, p: &Packed, (at, room): (Layout, Room), roots: Roots) -> Self {
        let (device, _, layout) = gpu;
        let nodes = buffer(device, "Ray Tree Nodes", &p.nodes, room.nodes);
        let tris = buffer(device, "Ray Tree Triangles", &p.tris, room.tris);
        let uvs = buffer(device, "Ray Tree UVs", &p.uvs, room.tris);
        let instances = buffer(device, "Ray Tree Instances", &p.instances, room.instances);
        let faces = buffer(device, "Ray Tree Faces", &p.faces, room.faces);
        let header = header_buffer(device, "Ray Tree Header", statics(p.header));
        let moving_header = header_buffer(device, "Ray Tree Moving Header", p.header);
        let storage = [&nodes, &tris, &uvs, &instances, &faces];
        let (group, moving_group) = groups(device, layout, (&header, &moving_header), storage);
        Self {
            header,
            moving_header,
            nodes,
            tris,
            uvs,
            instances,
            faces,
            group,
            moving_group,
            header_value: p.header,
            roots,
            slot: (at.geometry, at.moving.node),
            after: at.moving,
            tris_used: p.tris.len() as u32,
            moving_written: true,
        }
    }

    #[cfg(test)]
    pub(super) fn buffers(&self) -> [&wgpu::Buffer; 6] {
        [
            &self.header,
            &self.nodes,
            &self.tris,
            &self.uvs,
            &self.instances,
            &self.faces,
        ]
    }

    pub(super) fn bytes(&self) -> u64 {
        let all = [
            &self.header,
            &self.moving_header,
            &self.nodes,
            &self.tris,
            &self.uvs,
            &self.instances,
            &self.faces,
        ];
        all.iter().map(|b| b.size()).sum()
    }
}

pub(super) fn groups(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    (header, moving_header): (&wgpu::Buffer, &wgpu::Buffer),
    storage: [&wgpu::Buffer; 5],
) -> (wgpu::BindGroup, wgpu::BindGroup) {
    let group = |label, header: &wgpu::Buffer| {
        let entries: Vec<wgpu::BindGroupEntry> = (0..)
            .zip(std::iter::once(header).chain(storage))
            .map(|(binding, b)| wgpu::BindGroupEntry {
                binding,
                resource: b.as_entire_binding(),
            })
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
