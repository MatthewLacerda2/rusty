//! A mesh's structure for each way its faces are worn. A query culls what faces away, and wgpu
//! can spare no instance, so what a material draws from behind is in it turned.

use super::compact::{Held, Stage, Structure};
use super::{Geometry, Structures, Top, CORNER};
use crate::rays::mesh::{face, Runs};
use crate::rays::top::Place;
use crate::scene::MeshHandle;
use std::collections::BTreeSet;
use wgpu::util::DeviceExt;

/// `faces`: each run's cull mode; none when all draw their front.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::rays) struct Worn {
    pub mesh: MeshHandle,
    faces: Vec<u8>,
}

impl Worn {
    /// `faces`: its runs' [`face`] words.
    pub fn of(mesh: MeshHandle, runs: &Runs, faces: &[u32]) -> Self {
        let code = |run| {
            faces
                .get(run as usize)
                .map_or(face::SKIP, |f| f & face::BOTH)
        };
        let plain = (0..runs.count).all(|run| code(run) == face::FRONT);
        let faces = match plain {
            true => Vec::new(),
            false => (0..runs.count).map(|run| code(run) as u8).collect(),
        };
        Self { mesh, faces }
    }

    /// The triangles drawn from the front, then those from behind: a geometry each. One not
    /// drawn is a point, so the others keep their places.
    pub(super) fn corners(&self, runs: &Runs) -> [Vec<u32>; 2] {
        [(face::FRONT, [0, 1, 2]), (face::BACK, [0, 2, 1])].map(|(side, turn)| {
            let (mut corners, mut first, mut end) = (Vec::new(), 0, 0);
            for &(tris, run) in &runs.spans {
                let drawn = u32::from(self.faces[run as usize]) & side != 0;
                for _ in 0..tris {
                    corners.extend(turn.map(|c| first + if drawn { c } else { 0 }));
                    first += 3;
                }
                if drawn {
                    end = corners.len();
                }
            }
            // Never empty, for the other to be the second.
            corners.truncate(end.max(if side == face::FRONT { 3 } else { 0 }));
            corners
        })
    }
}

pub(super) struct Join {
    worn: Worn,
    first: u32,
    corners: Option<wgpu::Buffer>,
    /// And their first corner.
    sizes: Vec<(wgpu::BlasTriangleGeometrySizeDescriptor, u32)>,
}

impl Join {
    pub fn entry<'a>(
        &'a self,
        structures: &'a Structures,
        tris: &'a wgpu::Buffer,
    ) -> Option<wgpu::BlasBuildEntry<'a>> {
        let sizes = self.sizes.iter();
        let geometries = sizes.map(|(size, corner)| wgpu::BlasTriangleGeometry {
            size,
            vertex_buffer: tris,
            first_vertex: self.first,
            vertex_stride: CORNER,
            index_buffer: self.corners.as_ref(),
            first_index: self.corners.as_ref().map(|_| *corner),
            transform_buffer: None,
            transform_buffer_offset: None,
        });
        Some(wgpu::BlasBuildEntry {
            blas: &structures.blases.get(&self.worn)?.blas,
            geometry: wgpu::BlasGeometries::TriangleGeometries(geometries.collect()),
        })
    }
}

fn size(tris: u32, corners: Option<usize>) -> wgpu::BlasTriangleGeometrySizeDescriptor {
    wgpu::BlasTriangleGeometrySizeDescriptor {
        vertex_format: wgpu::VertexFormat::Float32x3,
        vertex_count: tris * 3,
        index_format: corners.map(|_| wgpu::IndexFormat::Uint32),
        index_count: corners.map(|n| n as u32),
        flags: wgpu::AccelerationStructureGeometryFlags::OPAQUE,
    }
}

impl Structures {
    /// Those `tops` place that it lacks.
    pub(super) fn join(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        geometry: Geometry,
        tops: &[(Top, &[Place])],
    ) -> Vec<Join> {
        use wgpu::AccelerationStructureFlags as F;
        let placed = tops.iter().flat_map(|(_, places)| *places);
        let lacks = |p: &&Place| !self.blases.contains_key(&p.worn);
        let lacked: BTreeSet<&Worn> = placed.filter(lacks).map(|p| &p.worn).collect();
        let mut joins = Vec::new();
        for worn in lacked {
            let Some(Some(root)) = geometry.roots.get(&worn.mesh) else {
                continue;
            };
            let (corners, sizes) = match worn.faces.is_empty() {
                true => (None, vec![(size(root.tris, None), 0)]),
                false => {
                    let [front, back] = worn.corners(&root.runs);
                    let mut sizes = vec![(size(root.tris, Some(front.len())), 0)];
                    if !back.is_empty() {
                        let after = front.len() as u32;
                        sizes.push((size(root.tris, Some(back.len())), after));
                    }
                    let all = [front, back].concat();
                    let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some("Ray Mesh Corners"),
                        contents: bytemuck::cast_slice(&all),
                        usage: wgpu::BufferUsages::BLAS_INPUT,
                    });
                    (Some(buffer), sizes)
                }
            };
            let descriptor = wgpu::CreateBlasDescriptor {
                label: Some("Ray Mesh"),
                flags: F::PREFER_FAST_TRACE | F::ALLOW_COMPACTION,
                update_mode: wgpu::AccelerationStructureUpdateMode::Build,
            };
            let descriptors = sizes.iter().map(|(size, _)| size.clone()).collect();
            let sized = wgpu::BlasGeometrySizeDescriptors::Triangles { descriptors };
            let blas = device.create_blas(&descriptor, sized);
            let held = Held {
                tris: root.tris,
                blas: Structure::new(blas, queue),
                stage: Stage::Built,
            };
            self.blases.insert(worn.clone(), held);
            joins.push(Join {
                worn: worn.clone(),
                first: root.tri * 3,
                corners,
                sizes,
            });
        }
        joins
    }

    /// Only of a mesh worn several ways.
    pub(super) fn forget_unworn(&mut self) {
        let meshes = self.blases.keys().map(|w| w.mesh);
        let twice: BTreeSet<MeshHandle> = (meshes.clone().zip(meshes.skip(1)))
            .filter_map(|(a, b)| (a == b).then_some(a))
            .collect();
        if twice.is_empty() {
            return;
        }
        let names = self.worn.iter().flatten();
        let named: BTreeSet<&Worn> = names.filter(|w| twice.contains(&w.mesh)).collect();
        self.blases
            .retain(|w, _| !twice.contains(&w.mesh) || named.contains(w));
    }
}

#[cfg(test)]
#[path = "worn_tests.rs"]
mod tests;
