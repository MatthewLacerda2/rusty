//! One level over a `BakeScene`'s world-space triangles, traced in `rt/bake.wgsl`; built once
//! per bake, on the bake's own device.

#[cfg(feature = "dev")]
pub mod backend;
#[cfg(test)]
mod probe;
#[cfg(any(test, feature = "dev"))]
pub mod tracer;

use wgpu::util::DeviceExt;

use super::build::{build, Node, TRIANGLES};
use super::gpu::{fits, Refused};
use crate::gpu::layout_entries::{storage_entry, uniform_entry};
use crate::gpu::ops::CountedDevice as _;
use rusty_lighting::lightmap::{source_table, triangles, BakeMesh, BakeRun, BakeScene, NO_EMITTER};

/// `rt::bake`'s bind group index.
pub const GROUP: u32 = 1;
/// `rt/bake.wgsl`'s `BAKE_SEEN`, `BAKE_BLOCKS` and `BAKE_GLOWS`.
pub const SEEN: u32 = 1 << 30;
pub const BLOCKS: u32 = 1 << 31;
pub const GLOWS: u32 = 1 << 29;
const RUN: u32 = GLOWS - 1;
/// `RUN_TWO_SIDED`.
const TWO_SIDED: u32 = 1;
const NONE: u32 = u32::MAX;

/// `word`: the run, [`SEEN`], [`BLOCKS`], [`GLOWS`]; `tri`: its place in `lightmap::triangles`;
/// `lamp`: `Tri::lamp`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct BakeTri {
    pub a: [f32; 3],
    pub word: u32,
    pub b: [f32; 3],
    pub tri: u32,
    pub c: [f32; 3],
    pub lamp: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct BakeRunData {
    pub albedo: [f32; 3],
    pub flags: u32,
    pub emission: [f32; 3],
    /// Its place in `lightmap::SourceTable::emitters`, or `lightmap::NO_EMITTER`.
    pub emitter: u32,
}

/// A triangle corner's vertex normal and its linear vertex colour, RGBA8.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct Corner {
    pub normal: [f32; 3],
    pub color: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
struct Header {
    root: u32,
    tris: u32,
    glowing: u32,
    pad: u32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct BakeTree {
    header: Header,
    nodes: Vec<Node>,
    tris: Vec<BakeTri>,
    runs: Vec<BakeRunData>,
    /// Per triangle, in `tris`' order.
    corners: Vec<[Corner; 3]>,
}

impl BakeTree {
    pub fn build(scene: &BakeScene) -> Self {
        Self::with_emitters(scene, &source_table(scene).run_emitters)
    }

    /// `run_emitters` is `lightmap::SourceTable::run_emitters`.
    pub fn with_emitters(scene: &BakeScene, run_emitters: &[Vec<u32>]) -> Self {
        let mut base = Vec::with_capacity(scene.meshes.len());
        let mut runs = Vec::new();
        for (m, mesh) in scene.meshes.iter().enumerate() {
            base.push(runs.len() as u32);
            runs.extend(run_data(mesh, run_emitters.get(m)));
        }
        assert!(runs.len() <= RUN as usize, "a bake's runs fit the run bits");
        let soup = triangles(scene);
        let tri = |(i, t): (usize, &rusty_lighting::lightmap::Tri)| {
            let mesh = &scene.meshes[t.mesh as usize];
            let run = base[t.mesh as usize] + mesh.run_index(t.first) as u32;
            let flags = (u32::from(t.seen) * SEEN)
                | (u32::from(t.blocks) * BLOCKS)
                | (u32::from(t.glows) * GLOWS);
            BakeTri {
                a: t.a.to_array(),
                word: run | flags,
                b: (t.a + t.e1).to_array(),
                tri: i as u32,
                c: (t.a + t.e2).to_array(),
                lamp: t.lamp,
            }
        };
        let tris: Vec<BakeTri> = soup.iter().enumerate().map(tri).collect();
        let corners = corners(scene, &soup);
        let corner = |p: [f32; 3]| glam::Vec3::from_array(p);
        let bounds: Vec<_> = (tris.iter())
            .map(|t| {
                let (a, b, c) = (corner(t.a), corner(t.b), corner(t.c));
                (a.min(b).min(c), a.max(b).max(c))
            })
            .collect();
        let (nodes, order) = build(&bounds, TRIANGLES);
        let header = Header {
            root: if nodes.is_empty() { NONE } else { 0 },
            tris: tris.len() as u32,
            glowing: soup.iter().filter(|t| t.glows).count() as u32,
            pad: 0,
        };
        Self {
            header,
            nodes,
            tris: order.iter().map(|&i| tris[i as usize]).collect(),
            corners: order.iter().map(|&i| corners[i as usize]).collect(),
            runs,
        }
    }

    pub fn bytes(&self) -> u64 {
        self.sizes().iter().map(|(_, b)| b).sum::<u64>() + size_of::<Header>() as u64
    }

    fn sizes(&self) -> [(&'static str, u64); 4] {
        let bytes = |n: usize, one: usize| (n.max(1) * one) as u64;
        [
            ("nodes", bytes(self.nodes.len(), size_of::<Node>())),
            ("triangles", bytes(self.tris.len(), size_of::<BakeTri>())),
            ("runs", bytes(self.runs.len(), size_of::<BakeRunData>())),
            (
                "corners",
                bytes(self.corners.len(), size_of::<[Corner; 3]>()),
            ),
        ]
    }
}

fn run_data<'a>(
    mesh: &'a BakeMesh,
    emitters: Option<&'a Vec<u32>>,
) -> impl Iterator<Item = BakeRunData> + 'a {
    let emitter = move |r: usize| emitters.and_then(|e| e.get(r).copied());
    let data = move |(r, run): (usize, &BakeRun)| BakeRunData {
        albedo: run.albedo.to_array(),
        emission: run.emissive.to_array(),
        emitter: emitter(r).unwrap_or(NO_EMITTER),
        flags: u32::from(run.two_sided) * TWO_SIDED,
    };
    mesh.runs.iter().enumerate().map(data)
}

fn corners(scene: &BakeScene, soup: &[rusty_lighting::lightmap::Tri]) -> Vec<[Corner; 3]> {
    let corners = |t: &rusty_lighting::lightmap::Tri| {
        let mesh = &scene.meshes[t.mesh as usize];
        [0, 1, 2].map(|k| {
            let at = mesh.indices[(t.first + k) as usize] as usize;
            Corner {
                normal: mesh.normals[at].to_array(),
                color: u32::from_le_bytes(mesh.color_at(at)),
            }
        })
    };
    soup.iter().map(corners).collect()
}

pub fn layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    let stage = wgpu::ShaderStages::COMPUTE;
    let mut entries = vec![uniform_entry(0, stage)];
    entries.extend((1..5).map(|b| storage_entry(b, stage)));
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Bake Ray Tree"),
        entries: &entries,
    })
}

pub struct GpuBakeTree {
    pub group: wgpu::BindGroup,
}

/// The first buffer past the device's limits: its name, bytes and the limit.
pub type TooLarge = (&'static str, u64, u64);

impl GpuBakeTree {
    pub fn upload(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        tree: &BakeTree,
    ) -> Result<Self, TooLarge> {
        fits(device, &tree.sizes()).map_err(|r: Refused| (r.buffer, r.bytes, r.limit))?;
        let header = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Bake Ray Tree Header"),
            contents: bytemuck::bytes_of(&tree.header),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let nodes = storage(device, "Bake Ray Tree Nodes", &tree.nodes);
        let tris = storage(device, "Bake Ray Tree Triangles", &tree.tris);
        let runs = storage(device, "Bake Ray Tree Runs", &tree.runs);
        let corners = storage(device, "Bake Ray Tree Corners", &tree.corners);
        let all = [&header, &nodes, &tris, &runs, &corners];
        let entries: Vec<wgpu::BindGroupEntry> = (0..)
            .zip(all)
            .map(|(binding, b)| wgpu::BindGroupEntry {
                binding,
                resource: b.as_entire_binding(),
            })
            .collect();
        let group = device.counted_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Bake Ray Tree"),
            layout,
            entries: &entries,
        });
        Ok(Self { group })
    }
}

fn storage<T: bytemuck::Pod>(device: &wgpu::Device, label: &str, items: &[T]) -> wgpu::Buffer {
    let one = [T::zeroed()];
    let items = if items.is_empty() { &one[..] } else { items };
    let bytes: &[u8] = bytemuck::cast_slice(items);
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: bytes.len() as u64,
        usage: wgpu::BufferUsages::STORAGE,
        mapped_at_creation: true,
    });
    // A failed allocation maps nothing: the device's error handler hears why.
    if let Ok(mut mapped) = buffer.slice(..).get_mapped_range_mut() {
        mapped.slice(..).copy_from_slice(bytes);
    }
    buffer.unmap();
    buffer
}

#[cfg(test)]
mod gpu_tests;
#[cfg(test)]
mod seam_tests;
#[cfg(test)]
mod tests;
