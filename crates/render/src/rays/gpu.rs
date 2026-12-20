use wgpu::util::DeviceExt;

use super::build::Node;
use super::top::{Bases, Header, Instance, Layout, Packed, NONE};
use crate::gpu::layout_entries::{storage_entry, uniform_entry};
use crate::gpu::ops::{CountedDevice as _, CountedQueue as _};

const STAGES: wgpu::ShaderStages = wgpu::ShaderStages::COMPUTE.union(wgpu::ShaderStages::FRAGMENT);
const WRITTEN: wgpu::BufferUsages = wgpu::BufferUsages::UNIFORM.union(wgpu::BufferUsages::COPY_DST);
#[cfg(not(test))]
const HEADER_USAGE: wgpu::BufferUsages = WRITTEN;
#[cfg(test)]
const HEADER_USAGE: wgpu::BufferUsages = WRITTEN.union(wgpu::BufferUsages::COPY_SRC);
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

/// `group` walks the static top alone, `moving_group` both.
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
    pub(super) after: Bases,
}

type Geometry = (wgpu::Buffer, wgpu::Buffer, wgpu::Buffer);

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
}

/// The lesser of the device's binding and buffer limits.
fn limit(device: &wgpu::Device) -> u64 {
    #[cfg(test)]
    if let Some(limit) = LIMIT.get() {
        return limit;
    }
    let limits = device.limits();
    limits
        .max_storage_buffer_binding_size
        .min(limits.max_buffer_size)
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

/// Made again on every upload.
fn top_sizes(p: &Packed, room: Room) -> [(&'static str, u64); 2] {
    [
        (
            "instances",
            bytes::<Instance>(p.instances.len() + room.instances),
        ),
        ("faces", bytes::<u32>(p.faces.len() + room.faces)),
    ]
}
type Gpu<'a> = (&'a wgpu::Device, &'a wgpu::Queue, &'a wgpu::BindGroupLayout);

/// Items a buffer holds past its packing, for the tops to grow into.
#[derive(Clone, Copy, Debug, Default)]
struct Room {
    nodes: usize,
    instances: usize,
    faces: usize,
}

impl Room {
    fn of(p: &Packed, at: Layout) -> Self {
        let moving = p.instances.len() - at.moving.instance as usize;
        let faces = p.faces.len() - at.moving.face as usize;
        Self {
            nodes: p.instances.len() * 2 + moving * 2 + 64,
            instances: moving * 2 + 16,
            faces: faces * 2 + 64,
        }
    }
}

/// `items` and `room` zeroed ones, or one zeroed item.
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
        usage: wgpu::BufferUsages::STORAGE
            | wgpu::BufferUsages::COPY_DST
            | wgpu::BufferUsages::COPY_SRC,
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

pub(super) fn count<T>(buffer: &wgpu::Buffer) -> u64 {
    buffer.size() / std::mem::size_of::<T>() as u64
}

impl GpuTree {
    /// Refused whole past the limit.
    pub(super) fn whole(gpu: Gpu, p: &Packed, at: Layout) -> Result<Self, Refused> {
        let device = gpu.0;
        let room = Room::of(p, at);
        let mut sizes = vec![
            ("nodes", bytes::<Node>(p.nodes.len() + room.nodes)),
            ("triangles", bytes::<super::mesh::Tri>(p.tris.len())),
            ("UVs", bytes::<super::mesh::TriUv>(p.uvs.len())),
        ];
        sizes.extend(top_sizes(p, room));
        fits(device, &sizes)?;
        Ok(Self::upload(gpu, p, (at, room)))
    }

    /// Bound in place of a refused tree.
    pub(super) fn empty(gpu: Gpu) -> Self {
        Self::upload(gpu, &Packed::empty(), (Layout::default(), Room::default()))
    }

    fn upload(gpu: Gpu, p: &Packed, (at, room): (Layout, Room)) -> Self {
        let device = gpu.0;
        let nodes = buffer(device, "Ray Tree Nodes", &p.nodes, room.nodes);
        let tris = buffer(device, "Ray Tree Triangles", &p.tris, 0);
        let uvs = buffer(device, "Ray Tree UVs", &p.uvs, 0);
        Self::with(gpu, p, (at, room), (nodes, tris, uvs))
    }

    /// Only the tops; `None` without room.
    pub(super) fn top(self, gpu: Gpu, top: &Packed, at: Layout) -> Option<Self> {
        let room = Room::of(top, at);
        let end = u64::from(at.geometry) + top.nodes.len() as u64;
        if count::<Node>(&self.nodes) < end || fits(gpu.0, &top_sizes(top, room)).is_err() {
            return None;
        }
        let offset = NODE * u64::from(at.geometry);
        gpu.1
            .counted_write_buffer(&self.nodes, offset, bytemuck::cast_slice(&top.nodes));
        Some(Self::with(
            gpu,
            top,
            (at, room),
            (self.nodes, self.tris, self.uvs),
        ))
    }

    fn with(
        (device, _, layout): Gpu,
        p: &Packed,
        (at, room): (Layout, Room),
        (nodes, tris, uvs): Geometry,
    ) -> Self {
        let header = header_buffer(device, "Ray Tree Header", statics(p.header));
        let moving_header = header_buffer(device, "Ray Tree Moving Header", p.header);
        let instances = buffer(device, "Ray Tree Instances", &p.instances, room.instances);
        let faces = buffer(device, "Ray Tree Faces", &p.faces, room.faces);
        let group = |label, header: &wgpu::Buffer| {
            let all = [header, &nodes, &tris, &uvs, &instances, &faces];
            let entries: Vec<wgpu::BindGroupEntry> = (0..)
                .zip(all)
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
        let (group, moving_group) = (
            group("Ray Tree", &header),
            group("Ray Tree With Moving", &moving_header),
        );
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
            after: at.moving,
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
