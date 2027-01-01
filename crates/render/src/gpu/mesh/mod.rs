use rusty_asset::mesh_data::UvSpan;
use rusty_components::mesh::{MeshRevision, Vertex};
use wgpu::util::DeviceExt as _;

use super::ops::CountedQueue as _;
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
    /// Upload `mesh`'s geometry and clusters under `id` at `revision`: what the
    /// extract (`upload_meshes_of`) and a load's warm-up (`render::warm`) both do
    /// with each slot [`stale_uploads`](crate::debug_meshes::stale_uploads)
    /// names, so the two can never upload differently.
    pub(crate) fn upload_geometry(
        &mut self,
        id: MeshId,
        revision: rusty_components::MeshRevision,
        mesh: &rusty_scene::MeshComponent,
    ) {
        self.update_gpu_mesh(id.clone(), revision, &mesh.vertices, &mesh.indices);
        self.attach_clusters(&id, (mesh.clusters(), &mesh.indices));
    }

    /// Packs the vertices (`pack`) and uploads them with the indices.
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
        let v_bytes: &[u8] = bytemuck::cast_slice(&packed);
        let i_bytes: &[u8] = bytemuck::cast_slice(indices);
        let num_vertices = vertices.len() as u32;
        let local_aabb = crate::debug_meshes::local_aabb(vertices);
        let skin_bounds = SkinBounds::from_vertices(vertices);
        self.retained.meshes.uploaded(&id);
        self.uploads.add((v_bytes.len() + i_bytes.len()) as u64);
        // The old lease first, so its rows are there to take.
        if let Some(existing) = self.gpu_meshes.get_mut(&id) {
            existing.skin = None;
        }
        let skin = self.lease_skin(&id, vertices);

        let queue = &self.queue;
        if let Some(existing) = self.gpu_meshes.get_mut(&id) {
            if existing.vertex_buffer.size() >= v_bytes.len() as u64
                && existing.index_buffer.size() >= i_bytes.len() as u64
            {
                existing.num_vertices = num_vertices;
                existing.num_indices = indices.len() as u32;
                existing.local_aabb = local_aabb;
                existing.skin_bounds = skin_bounds;
                existing.revision = revision;
                existing.clusters = None;
                existing.skin = skin;
                existing.uv_spans.clear();
                queue.counted_write_buffer(&existing.vertex_buffer, 0, v_bytes);
                queue.counted_write_buffer(&existing.index_buffer, 0, i_bytes);
                return;
            }
        }

        let buffer = |what: &str, contents, usage| {
            let label = format!("Mesh {what} ({})", id.0);
            let described = wgpu::util::BufferInitDescriptor {
                label: Some(&label),
                contents,
                usage,
            };
            self.device.create_buffer_init(&described)
        };
        let vertex_usage = wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST;
        let vertex_buffer = buffer("Vertices", v_bytes, vertex_usage);
        let index_buffer = buffer("Indices", i_bytes, INDEX_USAGE);

        self.gpu_meshes.insert(
            id,
            crate::GpuMesh {
                vertex_buffer,
                index_buffer,
                num_vertices,
                num_indices: indices.len() as u32,
                local_aabb,
                skin_bounds,
                revision,
                clusters: None,
                skin,
                uv_spans: Vec::new(),
            },
        );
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
