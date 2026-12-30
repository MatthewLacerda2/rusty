//! What each material slot of an entity is told to be, and what its faces measure.

use std::path::Path;

use glam::{Mat3, Mat4, Vec3};

use rusty_asset::part_size::{self, PartSize};
use rusty_asset::{import_cache, AssetRef, MaterialData, Vertex};
use rusty_scene::Scene;

pub struct SlotSurface {
    pub surface: Option<String>,
    pub part_m: Option<f32>,
    pub size: Option<PartSize>,
}

/// One row per material slot: a slot past the last run draws that run again.
pub fn surfaces(scene: &Scene, id: u32) -> Vec<SlotSurface> {
    let Some(shape) = Shape::of(scene, id) else {
        return Vec::new();
    };
    let listed = scene.world.material(id).map_or(0, |m| m.materials.len());
    let told = Model::of(scene, id).map(|m| m.told).unwrap_or_default();
    (0..shape.runs().max(listed))
        .map(|slot| {
            let run = slot.min(shape.runs().saturating_sub(1));
            let material = told.get(run).and_then(|(_, m)| m.as_ref());
            SlotSurface {
                surface: material.and_then(|m| m.surface.clone()),
                part_m: material.and_then(|m| m.part_m),
                size: shape.size(run),
            }
        })
        .collect()
}

/// A mesh's faces in the world, a skinned one's in its bind pose.
pub(super) struct Shape {
    pub positions: Vec<Vec3>,
    pub uvs: Vec<[f32; 2]>,
    runs: Vec<Vec<u32>>,
    /// The mean factor the object scales a length by.
    pub scale: f32,
}

impl Shape {
    pub fn of(scene: &Scene, id: u32) -> Option<Self> {
        let mesh = scene.world.mesh(id)?;
        let to_world = Mat3::from_mat4(scene.world.local_to_world(id));
        // A mirroring object or armature turns every face's winding over.
        let bind = mesh.bind_palette.first().copied().unwrap_or(Mat4::IDENTITY);
        let mirrored = to_world.determinant() * Mat3::from_mat4(bind).determinant() < 0.0;
        let end = mesh.indices.len() as u32;
        let run = |r: std::ops::Range<u32>| {
            let range = r.start.min(end) as usize..r.end.min(end) as usize;
            let mut indices = mesh.indices.get(range).unwrap_or_default().to_vec();
            if mirrored {
                indices.chunks_exact_mut(3).for_each(|t| t.swap(1, 2));
            }
            indices
        };
        Some(Self {
            positions: (mesh.vertices.iter())
                .map(|v| to_world * in_bind_pose(v, &mesh.bind_palette))
                .collect(),
            uvs: mesh.vertices.iter().map(|v| v.tex_coords).collect(),
            runs: mesh.index_ranges().map(run).collect(),
            scale: to_world.determinant().abs().cbrt(),
        })
    }

    pub fn runs(&self) -> usize {
        self.runs.len()
    }

    pub fn indices(&self, run: usize) -> &[u32] {
        self.runs.get(run).map_or(&[], Vec::as_slice)
    }

    pub fn size(&self, run: usize) -> Option<PartSize> {
        part_size::measure(&self.positions, self.indices(run))
    }
}

/// `blend_joints` of `common.wgsl` over the bind palette.
fn in_bind_pose(vertex: &Vertex, palette: &[Mat4]) -> Vec3 {
    let position = Vec3::from_array(vertex.position);
    let weights = vertex.joint_weights;
    if palette.is_empty() || weights.iter().sum::<f32>() < 0.01 {
        return position;
    }
    let skin = (vertex.joint_indices.iter().zip(weights))
        .filter_map(|(&joint, weight)| palette.get(joint as usize).map(|m| *m * weight))
        .fold(Mat4::ZERO, |sum, m| sum + m);
    let skinned = skin * position.extend(1.0);
    skinned.truncate() / skinned.w
}

/// The file a mesh was imported from; none where no model can be read.
pub(super) struct Model {
    pub path: String,
    /// The file's material for each run, with its place in the file.
    pub told: Vec<(Option<usize>, Option<MaterialData>)>,
    pub materials: Vec<MaterialData>,
}

impl Model {
    pub fn of(scene: &Scene, id: u32) -> Option<Self> {
        let at = AssetRef::parse(scene.world.mesh(id)?.asset_ref.as_deref()?).ok()?;
        let asset = import_cache::imported(Path::new(&at.path)).ok()?;
        let told = (asset.sub_mesh(&at.sub_object)?.ranges.iter())
            .map(|r| {
                (
                    r.material,
                    r.material.and_then(|m| asset.materials.get(m).cloned()),
                )
            })
            .collect();
        Some(Self {
            path: at.path,
            told,
            materials: asset.materials.clone(),
        })
    }
}
