//! The tree's buffers: each mesh's items at a place of their own (`arena`), written once
//! (`place`), with room for more.

mod arena;
mod place;

use wgpu::util::DeviceExt;

use super::bind::groups;
use super::build::Node;
use super::hardware::{Path, Structures, Support};
use super::mesh::{Extent, Tri, TriUv};
use super::top::{self, Bases, Header, Instance, Placed, Roots};
use crate::scene::MeshHandle;
use arena::Arena;

const WRITTEN: wgpu::BufferUsages = wgpu::BufferUsages::UNIFORM.union(wgpu::BufferUsages::COPY_DST);
#[cfg(not(test))]
const HEADER_USAGE: wgpu::BufferUsages = WRITTEN;
#[cfg(test)]
const HEADER_USAGE: wgpu::BufferUsages = WRITTEN.union(wgpu::BufferUsages::COPY_SRC);
const STORAGE: wgpu::BufferUsages = wgpu::BufferUsages::STORAGE
    .union(wgpu::BufferUsages::COPY_DST)
    .union(wgpu::BufferUsages::COPY_SRC);
pub(super) const NODE: u64 = size::<Node>();

/// `group` walks the static top alone, `moving_group` both. The nodes are a stand-in under
/// `hardware`, which never reads them.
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
    header_value: Header,
    pub(super) roots: Roots,
    node_space: Arena,
    tri_space: Arena,
    /// First node, length.
    pub(super) tops: [(u32, u32); 2],
    /// The moving top's first instance and face.
    after: Bases,
    pub(super) moving_written: bool,
    /// The moving top holds nothing.
    still: bool,
    path: Path,
    built: bool,
    pub(super) hardware: Option<Structures>,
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
    pub(super) static TRI_ROOM: std::cell::Cell<Option<u32>> = const { std::cell::Cell::new(None) };
}

/// The lesser of the device's binding and buffer limits.
fn limit(device: &wgpu::Device) -> u64 {
    #[cfg(test)]
    if let Some(limit) = LIMIT.get() {
        return limit;
    }
    crate::setup::limits::storage_buffer(&device.limits())
}

fn tri_room() -> u32 {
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

const fn size<T>() -> u64 {
    std::mem::size_of::<T>() as u64
}

pub(super) type Gpu<'a> = (&'a wgpu::Device, &'a wgpu::Queue, &'a Support);

/// In items.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Need {
    nodes: u32,
    tris: u32,
    instances: u32,
    faces: u32,
}

impl Need {
    /// With room for what may join.
    pub fn of(meshes: impl Iterator<Item = Extent>, tops: [&[Placed]; 2]) -> Self {
        let faces = |placed: &[Placed]| placed.iter().map(|p| p.faces.len() as u32).sum::<u32>();
        let [statics, moving] = tops.map(|placed| placed.len() as u32);
        let all = statics + moving;
        let tris = tri_room();
        let mut need = Self {
            nodes: tops.map(top::room).iter().sum::<u32>() + (all + moving + tris) * 2 + 64,
            tris,
            instances: all + moving * 2 + 16,
            faces: tops.map(faces).iter().sum::<u32>() + faces(tops[1]) * 2 + 64,
        };
        for mesh in meshes {
            need.nodes += mesh.nodes;
            need.tris += mesh.tris;
        }
        need
    }

    pub fn fits(self, device: &wgpu::Device, path: Path) -> Result<(), Refused> {
        fits(device, &self.sizes(path))
    }

    fn sizes(self, path: Path) -> [(&'static str, u64); 5] {
        let walked = if path == Path::Shader { self.nodes } else { 0 };
        let bytes = |items: u32, item| u64::from(items.max(1)) * item;
        [
            ("nodes", bytes(walked, NODE)),
            ("triangles", bytes(self.tris, size::<Tri>())),
            ("UVs", bytes(self.tris, size::<TriUv>())),
            ("instances", bytes(self.instances, size::<Instance>())),
            ("faces", bytes(self.faces, 4)),
        ]
    }
}

fn header_buffer(device: &wgpu::Device, label: &str) -> wgpu::Buffer {
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some(label),
        contents: bytemuck::bytes_of(&Header::EMPTY),
        usage: HEADER_USAGE,
    })
}

fn storage(device: &wgpu::Device, path: Path, (name, size): (&str, u64)) -> wgpu::Buffer {
    let built_from = path == Path::Hardware && name == "triangles";
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(&format!("Ray Tree {name}")),
        size,
        usage: match built_from {
            true => STORAGE.union(wgpu::BufferUsages::BLAS_INPUT),
            false => STORAGE,
        },
        mapped_at_creation: false,
    })
}

impl GpuTree {
    /// `None` when the hardware's structures fail.
    pub(super) fn new(gpu: Gpu, need: Need, path: Path) -> Option<Self> {
        let hardware = match path {
            Path::Shader => None,
            Path::Hardware => Some(
                gpu.2
                    .held(Structures::empty(gpu.0, need.instances as usize))?,
            ),
        };
        let buffers = need.sizes(path).map(|sized| storage(gpu.0, path, sized));
        Some(Self::over(gpu, buffers, (path, hardware)))
    }

    /// Bound in place of a refused tree.
    pub(super) fn empty(gpu: Gpu) -> Self {
        let sizes = Need::default().sizes(Path::Shader);
        let buffers = sizes.map(|sized| storage(gpu.0, Path::Shader, sized));
        Self::over(gpu, buffers, (Path::Shader, None))
    }

    fn over(
        gpu: Gpu,
        [nodes, tris, uvs, instances, faces]: [wgpu::Buffer; 5],
        (path, hardware): (Path, Option<Structures>),
    ) -> Self {
        let header = header_buffer(gpu.0, "Ray Tree Header");
        let moving_header = header_buffer(gpu.0, "Ray Tree Moving Header");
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
            header_value: Header::EMPTY,
            roots: Roots::new(),
            node_space: Arena::default(),
            tri_space: Arena::default(),
            tops: [(0, 0); 2],
            after: Bases::default(),
            moving_written: true,
            still: true,
            path,
            built: false,
            hardware,
        }
    }

    pub(super) fn path(&self) -> Path {
        self.path
    }

    /// Mostly room, as when much of the scene left.
    pub(super) fn is_roomy(&self) -> bool {
        let held = u64::from(self.tri_space.held()) * 2 + u64::from(tri_room()) * 16;
        self.tris.size() > held * size::<Tri>()
    }

    pub(super) fn leave(&mut self, mesh: MeshHandle) {
        if let Some(Some(root)) = self.roots.remove(&mesh) {
            self.node_space.give((root.at, root.nodes));
            self.tri_space.give((root.tri, root.tris));
        }
        if let Some(held) = &mut self.hardware {
            held.blases.remove(&mesh);
        }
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

    fn regroup(&mut self, gpu: Gpu) {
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

#[cfg(test)]
mod room_gpu_tests;
