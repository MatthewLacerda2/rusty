use super::anim_data::AnimationClip;
use super::material_range::MaterialRange;
use glam::Vec3;

pub mod shared;
mod skin;
mod uv_span;
mod validate;
mod vertex;

pub use shared::Shared;
pub use skin::{JointTransform, SkinData};
pub use uv_span::UvSpan;
pub use vertex::Vertex;

/// A material's labels. What it looks like is the project material of its name.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MaterialData {
    pub name: String,
    /// `extras.surface`.
    pub surface: Option<String>,
    /// `extras.part_m`, metres.
    pub part_m: Option<f32>,
}

/// `id` is the source mesh's name, else `mesh_<n>`.
#[derive(Clone, Debug, PartialEq)]
pub struct SubMesh {
    pub id: String,
    pub vertices: Shared<Vertex>,
    pub indices: Shared<u32>,
    /// Index order, covering all (Unity's sub-meshes).
    pub ranges: Vec<MaterialRange>,
    pub skin: Option<SkinData>,
    pub clips: Vec<AnimationClip>,
    /// Blender's *object* name (`id` is the mesh-data's).
    pub node_name: Option<String>,
    /// Building them reorders `indices` (`clusters::apply`): the two go together.
    pub clusters: Option<std::sync::Arc<super::clusters::Clusters>>,
    /// What only the GPU draws (`mesh_lods::apply`).
    pub lods: Option<std::sync::Arc<super::mesh_lods::MeshLods>>,
}

impl SubMesh {
    #[cfg(test)]
    pub fn first_material(&self) -> Option<usize> {
        self.ranges.first().and_then(|r| r.material)
    }

    pub fn bounds(&self) -> Option<(Vec3, Vec3)> {
        let mut iter = self.vertices.iter();
        let first = iter.next()?;
        let mut min = Vec3::from_array(first.position);
        let mut max = min;
        for v in iter {
            let p = Vec3::from_array(v.position);
            min = min.min(p);
            max = max.max(p);
        }
        Some((min, max))
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ImportedAsset {
    pub sub_meshes: Vec<SubMesh>,
    pub materials: Vec<MaterialData>,
    /// Parents before children, joints left out; none for `.obj`.
    pub nodes: Vec<super::model_node::ModelNode>,
}

impl ImportedAsset {
    pub fn sub_mesh(&self, id: &str) -> Option<&SubMesh> {
        self.sub_meshes.iter().find(|m| m.id == id)
    }

    pub fn sub_mesh_ids(&self) -> Vec<String> {
        self.sub_meshes.iter().map(|m| m.id.clone()).collect()
    }
}
