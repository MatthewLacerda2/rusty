use rusty_asset::mesh_data::UvSpan;
use rusty_components::mesh::{MeshRevision, Vertex};
use wgpu::util::DeviceExt as _;

use super::ops::CountedQueue as _;
use crate::lod::mesh_levels::{MeshLevels, ObjectLevels};
use crate::SkinBounds;

mod pack;
pub(crate) mod skins;

pub(crate) use pack::{LINES, POSITIONS, VERTICES};

const INDEX_USAGE: wgpu::BufferUsages = wgpu::BufferUsages::INDEX
    .union(wgpu::BufferUsages::STORAGE)
    .union(wgpu::BufferUsages::COPY_DST);

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct MeshId(pub String);

impl MeshId {
    pub fn from_mesh(mesh: &rusty_scene::MeshComponent) -> Self {
        let (kind, asset) = (&mesh.primitive_type, mesh.asset_ref.as_deref());
        let cuts = Some(mesh.subdivisions).filter(|&n| n != 1);
        let cuts = cuts.map(|n| format!("|{n}")).unwrap_or_default();
        let own = mesh.own_geometry.map(|r| format!("|own{r:?}"));
        let own = own.unwrap_or_default();
        MeshId(format!("{kind}|{}{cuts}{own}", asset.unwrap_or("")))
    }
}

impl crate::Renderer {
    /// Upload `mesh`'s geometry, levels and clusters under `id` at `revision`: what the
    /// extract (`upload_meshes_of`) and a load's warm-up (`render::warm`) both do
    /// with each slot [`stale_uploads`](crate::debug_meshes::stale_uploads)
    /// names, so the two can never upload differently.
    pub(crate) fn upload_geometry(
        &mut self,
        id: MeshId,
        revision: rusty_components::MeshRevision,
        mesh: &rusty_scene::MeshComponent,
    ) {
        self.upload_mesh(&id, revision, mesh);
        self.attach_clusters(&id, (mesh.clusters(), &mesh.indices));
    }

    fn upload_mesh(
        &mut self,
        id: &MeshId,
        revision: MeshRevision,
        mesh: &rusty_scene::MeshComponent,
    ) {
        let (vertices, full) = (&mesh.vertices, &mesh.indices);
        let most = self.device.limits().max_buffer_size;
        let lods = mesh.lods().filter(|lods| {
            let bytes = std::mem::size_of_val(&full[..]) + lods.bytes();
            bytes as u64 <= most
        });
        let Some(lods) = lods else {
            return self.update_gpu_mesh(id.clone(), revision, vertices, full);
        };
        let coarser = lods.levels.iter().flat_map(|level| &level.indices);
        let all: Vec<u32> = full.iter().chain(coarser).copied().collect();
        self.update_gpu_mesh(id.clone(), revision, vertices, &all);
        if let Some(gpu) = self.gpu_meshes.get_mut(id) {
            let first = full.len() as u32;
            gpu.num_indices = first;
            let (min, max) = gpu.local_aabb;
            let at = (first, min.distance(max));
            gpu.levels = Some(MeshLevels::of(lods, mesh.index_ranges(), at).into());
        }
    }

    /// Packs the vertices (`pack`) and uploads them with the indices, into the buffers `id` has
    /// where they fit.
    pub fn update_gpu_mesh(
        &mut self,
        id: MeshId,
        revision: MeshRevision,
        vertices: &[Vertex],
        indices: &[u32],
    ) {
        if !crate::debug_meshes::has_geometry(vertices, indices) {
            return;
        }
        let packed = pack::vertices(vertices);
        let bytes: [&[u8]; 2] = [bytemuck::cast_slice(&packed), bytemuck::cast_slice(indices)];
        self.retained.meshes.uploaded(&id);
        self.uploads.add((bytes[0].len() + bytes[1].len()) as u64);
        // Its leases are given back before the next is taken.
        let old = self.gpu_meshes.remove(&id);
        let old = old.map(|m| [m.vertex_buffer, m.index_buffer]);
        let [vertex_buffer, index_buffer] = self.mesh_buffers(&id, old, bytes);
        let skin = self.lease_skin(&id, vertices);
        let mesh = crate::GpuMesh {
            vertex_buffer,
            index_buffer,
            num_vertices: vertices.len() as u32,
            num_indices: indices.len() as u32,
            local_aabb: crate::debug_meshes::local_aabb(vertices),
            skin_bounds: SkinBounds::from_vertices(vertices),
            revision,
            clusters: None,
            skin,
            uv_spans: Vec::new(),
            levels: None,
        };
        self.gpu_meshes.insert(id, mesh);
    }

    fn mesh_buffers(
        &self,
        id: &MeshId,
        old: Option<[wgpu::Buffer; 2]>,
        bytes: [&[u8]; 2],
    ) -> [wgpu::Buffer; 2] {
        let holds = |old: &[wgpu::Buffer; 2]| {
            (old.iter().zip(bytes)).all(|(buffer, bytes)| buffer.size() >= bytes.len() as u64)
        };
        if let Some(old) = old.filter(holds) {
            for (buffer, bytes) in old.iter().zip(bytes) {
                self.queue.counted_write_buffer(buffer, 0, bytes);
            }
            return old;
        }
        let vertex_usage = wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST;
        let kinds = [("Vertices", vertex_usage), ("Indices", INDEX_USAGE)];
        std::array::from_fn(|i| {
            let (what, usage) = kinds[i];
            let label = format!("Mesh {what} ({})", id.0);
            let described = wgpu::util::BufferInitDescriptor {
                label: Some(&label),
                contents: bytes[i],
                usage,
            };
            self.device.create_buffer_init(&described)
        })
    }

    fn lease_skin(&mut self, id: &MeshId, vertices: &[Vertex]) -> Option<skins::SkinLease> {
        let rows = pack::skins(vertices)?;
        let gpu = (&self.device, &self.queue);
        let lease = (self.draw_buffers).lease_skin(gpu, &self.entity_bones_layout, &rows);
        match &lease {
            Some(lease) => self.uploads.add(lease.bytes()),
            None => log::warn!("[Mesh] {}: no room for its skin, so it draws unposed", id.0),
        }
        lease
    }
}

type Aabb = (glam::Vec3, glam::Vec3);
type DrawnAs = (
    Vec<((usize, std::ops::Range<u32>), UvSpan)>,
    Aabb,
    Option<ObjectLevels>,
);

impl crate::GpuMesh {
    /// For a pipeline over [`VERTICES`].
    pub(crate) fn bind(&self, pass: &mut wgpu::RenderPass) {
        self.bind_positions(pass);
        let surfaces = pack::POSITION_BYTES * u64::from(self.num_vertices);
        let end = surfaces + pack::SURFACE_BYTES * u64::from(self.num_vertices);
        pass.set_vertex_buffer(1, self.vertex_buffer.slice(surfaces..end));
    }

    /// For a pipeline over [`POSITIONS`].
    pub(crate) fn bind_positions(&self, pass: &mut wgpu::RenderPass) {
        let end = pack::POSITION_BYTES * u64::from(self.num_vertices);
        pass.set_vertex_buffer(0, self.vertex_buffer.slice(..end));
        pass.set_index_buffer(self.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
    }

    /// `DrawUniforms::skin_base`.
    pub(crate) fn skin_base(&self) -> u32 {
        self.skin.as_ref().map_or(0, skins::SkinLease::base)
    }

    pub(crate) fn bytes(&self) -> u64 {
        let skin = self.skin.as_ref().map_or(0, skins::SkinLease::bytes);
        self.vertex_buffer.size() + self.index_buffer.size() + skin
    }

    pub(crate) fn runs(
        &self,
        mesh: &rusty_scene::MeshComponent,
        material: Option<&rusty_components::MaterialComponent>,
    ) -> Vec<(usize, std::ops::Range<u32>)> {
        let runs = rusty_components::mesh::clip_runs(mesh.index_ranges(), self.num_indices);
        rusty_components::mesh::material_runs(runs, material.map(|m| m.materials.len()))
    }

    /// [`Self::runs`], each with the reach of its UV0.
    pub(crate) fn measured_runs(
        &mut self,
        mesh: &rusty_scene::MeshComponent,
        material: Option<&rusty_components::MaterialComponent>,
    ) -> Vec<((usize, std::ops::Range<u32>), UvSpan)> {
        let runs = self.runs(mesh, material).into_iter();
        runs.map(|(slot, run)| ((slot, run.clone()), self.uv_span(mesh, run)))
            .collect()
    }

    /// No levels where a shader moves the vertices.
    pub(crate) fn drawn_as(
        &mut self,
        mesh: &rusty_scene::MeshComponent,
        material: Option<&rusty_components::MaterialComponent>,
        moving: bool,
    ) -> DrawnAs {
        let levels = self.levels.clone().filter(|_| !moving);
        let levels = levels.map(|levels| ObjectLevels::of(levels, mesh));
        (self.measured_runs(mesh, material), self.local_aabb, levels)
    }

    fn uv_span(&mut self, mesh: &rusty_scene::MeshComponent, run: std::ops::Range<u32>) -> UvSpan {
        if let Some((_, span)) = self.uv_spans.iter().find(|(of, _)| *of == run) {
            return *span;
        }
        // A mesh put aside from its buffers has nothing to measure.
        let indices = mesh.indices.get(run.start as usize..run.end as usize);
        let Some(indices) = indices.filter(|_| !mesh.vertices.is_empty()) else {
            return UvSpan::ENDLESS;
        };
        let span = UvSpan::of(&mesh.vertices, indices);
        self.uv_spans.push((run, span));
        span
    }
}

#[cfg(test)]
#[path = "id_tests.rs"]
mod id_tests;

#[cfg(test)]
mod gpu_tests;
#[cfg(test)]
mod packed_gpu_tests;
