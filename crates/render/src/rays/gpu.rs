//! The tree's buffers, uploaded whole with room; `place.rs` writes them after.

use wgpu::util::DeviceExt;

use super::bind::{groups, path_of};
use super::build::Node;
use super::hardware::{Blases, Geometry, Path, Structures, Support};
use super::mesh::{Tri, TriUv};
use super::top::{Bases, Header, Instance, Layout, Packed, Place, Roots, NONE};
use crate::scene::MeshHandle;
use rusty_components::mesh::MeshRevision;

const WRITTEN: wgpu::BufferUsages = wgpu::BufferUsages::UNIFORM.union(wgpu::BufferUsages::COPY_DST);
#[cfg(not(test))]
const HEADER_USAGE: wgpu::BufferUsages = WRITTEN;
#[cfg(test)]
const HEADER_USAGE: wgpu::BufferUsages = WRITTEN.union(wgpu::BufferUsages::COPY_SRC);
pub(super) const STORAGE: wgpu::BufferUsages = wgpu::BufferUsages::STORAGE
    .union(wgpu::BufferUsages::COPY_DST)
    .union(wgpu::BufferUsages::COPY_SRC);
pub(super) const NODE: u64 = std::mem::size_of::<Node>() as u64;

/// `group` walks the static top alone, `moving_group` both. Nodes: mesh trees, the static
/// top's slot, movers' mesh trees, the moving top; a stand-in under `hardware`.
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
    pub(super) hardware: Option<Structures>,
}

/// What the hardware's structures need beside the packing.
pub(super) struct Feed {
    pub meshes: Vec<(MeshHandle, MeshRevision)>,
    pub kept: Blases,
    pub places: [Vec<Place>; 2],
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
    crate::setup::limits::storage_buffer(&device.limits())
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

pub(super) type Gpu<'a> = (&'a wgpu::Device, &'a wgpu::Queue, &'a Support);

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
    (items, room): (&[T], usize),
    usage: wgpu::BufferUsages,
) -> wgpu::Buffer {
    let mut all = items.to_vec();
    all.resize(
        items.len() + room.max(usize::from(items.is_empty())),
        T::zeroed(),
    );
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some(label),
        contents: bytemuck::cast_slice(&all),
        usage,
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

/// The triangles', which the hardware's structures are built from.
pub(super) fn tri_usage(path: Path) -> wgpu::BufferUsages {
    match path {
        Path::Shader => STORAGE,
        Path::Hardware => STORAGE.union(wgpu::BufferUsages::BLAS_INPUT),
    }
}

impl GpuTree {
    /// Refused whole past the limit; the hardware's path is asked by a `feed`.
    pub(super) fn whole(
        gpu: Gpu,
        p: &Packed,
        (at, roots): (Layout, Roots),
        feed: Option<Feed>,
    ) -> Result<Self, Refused> {
        let device = gpu.0;
        let room = Room::of(p, at);
        let asked = feed.is_some();
        let nodes = if asked { 0 } else { p.nodes.len() + room.nodes };
        let sizes = [
            ("nodes", bytes::<Node>(nodes)),
            ("triangles", bytes::<Tri>(p.tris.len() + room.tris)),
            ("UVs", bytes::<TriUv>(p.uvs.len() + room.tris)),
            (
                "instances",
                bytes::<Instance>(p.instances.len() + room.instances),
            ),
            ("faces", bytes::<u32>(p.faces.len() + room.faces)),
        ];
        fits(device, &sizes)?;
        let mut made = Self::upload(gpu, p, (at, room), (roots, feed));
        if asked && made.hardware.is_none() {
            let roots = std::mem::take(&mut made.roots);
            drop(made);
            return Self::whole(gpu, p, (at, roots), None);
        }
        Ok(made)
    }

    /// Bound in place of a refused tree.
    pub(super) fn empty(gpu: Gpu) -> Self {
        let at = (Layout::default(), Room::default());
        Self::upload(gpu, &Packed::empty(), at, (Roots::new(), None))
    }

    fn upload(
        gpu: Gpu,
        p: &Packed,
        (at, room): (Layout, Room),
        (roots, feed): (Roots, Option<Feed>),
    ) -> Self {
        let (device, queue, support) = gpu;
        let path = feed.as_ref().map_or(Path::Shader, |_| Path::Hardware);
        let sized = match path {
            Path::Shader => (&p.nodes[..], room.nodes),
            Path::Hardware => (&[][..], 0),
        };
        let nodes = buffer(device, "Ray Tree Nodes", sized, STORAGE);
        let sized = (&p.tris[..], room.tris);
        let tris = buffer(device, "Ray Tree Triangles", sized, tri_usage(path));
        let uvs = buffer(device, "Ray Tree UVs", (&p.uvs, room.tris), STORAGE);
        let sized = (&p.instances[..], room.instances);
        let instances = buffer(device, "Ray Tree Instances", sized, STORAGE);
        let faces = buffer(device, "Ray Tree Faces", (&p.faces, room.faces), STORAGE);
        let hardware = feed.and_then(|feed| {
            let geometry = Geometry {
                tris: &tris,
                roots: &roots,
                joined: &feed.meshes,
            };
            let [statics, movers] = &feed.places;
            let gpu = (device, queue);
            support.held(Structures::whole(
                gpu,
                geometry,
                feed.kept,
                [statics, movers],
            ))
        });
        let header = header_buffer(device, "Ray Tree Header", statics(p.header));
        let moving_header = header_buffer(device, "Ray Tree Moving Header", p.header);
        let storage = [&nodes, &tris, &uvs, &instances, &faces];
        let headers = (&header, &moving_header);
        let (group, moving_group) = groups(gpu, headers, storage, hardware.as_ref());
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
            hardware,
        }
    }

    pub(super) fn path(&self) -> Path {
        path_of(self.hardware.as_ref())
    }

    fn storage(&self) -> [&wgpu::Buffer; 5] {
        [
            &self.nodes,
            &self.tris,
            &self.uvs,
            &self.instances,
            &self.faces,
        ]
    }

    pub(super) fn regroup(&mut self, gpu: Gpu) {
        let headers = (&self.header, &self.moving_header);
        let hardware = self.hardware.as_ref();
        (self.group, self.moving_group) = groups(gpu, headers, self.storage(), hardware);
    }

    #[cfg(test)]
    pub(super) fn buffers(&self) -> [&wgpu::Buffer; 6] {
        let [nodes, tris, uvs, instances, faces] = self.storage();
        [&self.header, nodes, tris, uvs, instances, faces]
    }

    pub(super) fn bytes(&self) -> u64 {
        let headers = [&self.header, &self.moving_header];
        let all = headers.into_iter().chain(self.storage());
        all.map(wgpu::Buffer::size).sum()
    }
}
