use rusty_asset::mesh_data::Shared;
use rusty_asset::{AnimationClip, SkinData};
use serde::{Deserialize, Serialize};
use std::ops::Range;

mod data;
mod geometry;
mod lods;
pub mod primitives;
mod receive_gi;
mod runs;
mod shadow_casting;
mod skeleton;

pub use data::{area_weighted_normals, MeshData, MAX_INDICES, MAX_VERTICES, SCENE_KIND};
pub use receive_gi::ReceiveGi;
pub use runs::{clip_runs, material_runs};
/// A test hook, for `edit`'s tests.
#[doc(hidden)]
pub use rusty_asset::mesh_data::shared::copies;
pub use rusty_asset::Vertex;
pub use shadow_casting::ShadowCasting;
pub use skeleton::{BoneBinding, BoneBody};

pub use rusty_asset::MeshRevision;

pub const NO_RAY_MESH: &str = "None";

#[derive(Debug, Serialize, Deserialize)]
pub struct MeshComponent {
    pub primitive_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asset_ref: Option<String>,
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub subdivisions: u32,
    /// A piece's Scale Factor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset_scale: Option<f32>,
    /// Unity's *Cast Shadows*. Always written, so `Component.Get` reads `On` too.
    #[serde(default)]
    pub cast_shadows: ShadowCasting,
    #[serde(default = "one_f32")]
    pub scale_in_lightmap: f32,
    /// Unity's *Receive Global Illumination*.
    #[serde(default)]
    pub receive_gi: ReceiveGi,
    /// What rays hit in its place, by a clump of grass's names, or `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ray_mesh: Option<String>,
    #[serde(default = "white", skip_serializing_if = "is_white")]
    pub ray_mesh_color: [f32; 3],
    /// Shared with other instances: edit only through `vertices_mut`.
    #[serde(skip)]
    pub vertices: Shared<Vertex>,
    #[serde(skip)]
    pub indices: Shared<u32>,
    #[serde(skip)]
    pub ranges: Vec<Range<u32>>,
    #[serde(skip)]
    pub bind_palette: Vec<glam::Mat4>,
    #[serde(skip)]
    pub skin: Option<SkinData>,
    #[serde(skip)]
    pub clips: Vec<AnimationClip>,
    #[serde(skip)]
    pub pose_palette: Vec<glam::Mat4>,
    /// The bone GameObjects this skin is driven by, plus the designer's per-bone
    /// overrides. Only the overrides are saved, and only when there are any.
    #[serde(default, skip_serializing_if = "BoneBinding::is_unmodified")]
    pub skeleton: BoneBinding,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub max_draw_distance: f32,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub min_screen_size: f32,
    /// Or [`Self::PICKED_LOD`].
    #[serde(default = "picked_lod", skip_serializing_if = "is_picked_lod")]
    pub force_mesh_lod: i32,
    #[serde(default = "one_f32", skip_serializing_if = "is_one_f32")]
    pub mesh_lod_bias: f32,
    /// A renderer re-uploads only past it: a whole-buffer write sets a [`MeshRevision::next`].
    #[serde(skip)]
    pub revision: MeshRevision,
    #[serde(skip)]
    pub own_geometry: Option<MeshRevision>,
    #[serde(skip)]
    pub clusters: Option<(
        MeshRevision,
        std::sync::Arc<rusty_asset::clusters::Clusters>,
    )>,
    #[serde(skip)]
    pub lods: Option<(
        MeshRevision,
        std::sync::Arc<rusty_asset::mesh_lods::MeshLods>,
    )>,
}

fn one() -> u32 {
    1
}

fn one_f32() -> f32 {
    1.0
}

fn is_one_f32(v: &f32) -> bool {
    *v == 1.0
}

fn picked_lod() -> i32 {
    MeshComponent::PICKED_LOD
}

fn is_picked_lod(level: &i32) -> bool {
    *level == picked_lod()
}

fn white() -> [f32; 3] {
    [1.0; 3]
}

fn is_white(color: &[f32; 3]) -> bool {
    *color == white()
}

fn is_one(n: &u32) -> bool {
    *n == 1
}

fn is_zero(v: &f32) -> bool {
    *v == 0.0
}

impl MeshComponent {
    pub const PICKED_LOD: i32 = -1;

    /// Unity has no upper bound; past a few, `max_map_edge` caps the map.
    pub const SCALE_IN_LIGHTMAP: std::ops::RangeInclusive<f32> = 0.0..=64.0;

    pub fn reads_probes(&self) -> bool {
        self.receive_gi == ReceiveGi::LightProbes || self.scale_in_lightmap <= 0.0
    }

    /// A test hook.
    #[doc(hidden)]
    pub fn has_lightmap_uv(&self) -> bool {
        self.vertices.iter().any(|v| v.lightmap_uv != [0.0, 0.0])
    }

    pub fn has_vertex_colors(&self) -> bool {
        self.vertices.iter().any(|v| v.color[..3] != [255; 3])
    }

    pub fn new(
        primitive_type: impl Into<String>,
        vertices: impl Into<Shared<Vertex>>,
        indices: impl Into<Shared<u32>>,
    ) -> Self {
        Self {
            primitive_type: primitive_type.into(),
            asset_ref: None,
            offset_scale: None,
            subdivisions: 1,
            cast_shadows: ShadowCasting::On,
            scale_in_lightmap: 1.0,
            receive_gi: ReceiveGi::Lightmaps,
            ray_mesh: None,
            ray_mesh_color: white(),
            vertices: vertices.into(),
            indices: indices.into(),
            ranges: Vec::new(),
            bind_palette: Vec::new(),
            skin: None,
            clips: Vec::new(),
            pose_palette: Vec::new(),
            skeleton: BoneBinding::default(),
            max_draw_distance: 0.0,
            min_screen_size: 0.0,
            force_mesh_lod: Self::PICKED_LOD,
            mesh_lod_bias: 1.0,
            revision: MeshRevision::next(),
            own_geometry: None,
            clusters: None,
            lods: None,
        }
    }

    pub fn clusters(&self) -> Option<&rusty_asset::clusters::Clusters> {
        let (of, clusters) = self.clusters.as_ref()?;
        (*of == self.revision).then_some(clusters)
    }

    pub fn reference_only(&self) -> Self {
        serde_json::to_value(self)
            .and_then(serde_json::from_value)
            .unwrap_or_else(|_| Self::new(self.primitive_type.clone(), Vec::new(), Vec::new()))
    }

    pub fn index_ranges(&self) -> impl Iterator<Item = Range<u32>> + '_ {
        let whole = self
            .ranges
            .is_empty()
            .then_some(0..self.indices.len() as u32);
        whole.into_iter().chain(self.ranges.iter().cloned())
    }

    pub fn named_ray_mesh(&self) -> Option<&str> {
        self.ray_mesh.as_deref().filter(|name| *name != NO_RAY_MESH)
    }

    pub fn active_palette(&self) -> &[glam::Mat4] {
        if self.pose_palette.is_empty() {
            &self.bind_palette
        } else {
            &self.pose_palette
        }
    }

    pub fn culls_when_small(&self) -> bool {
        self.max_draw_distance > 0.0 || self.min_screen_size > 0.0
    }

    pub fn is_skinned(&self) -> bool {
        self.skin.is_some()
    }

    pub fn world_aabb(&self, world_matrix: glam::Mat4) -> Option<(glam::Vec3, glam::Vec3)> {
        if self.vertices.is_empty() {
            return None;
        }
        let mut min = glam::Vec3::splat(f32::MAX);
        let mut max = glam::Vec3::splat(f32::MIN);
        for v in &self.vertices {
            let world_pos = world_matrix.transform_point3(glam::Vec3::from_array(v.position));
            min = min.min(world_pos);
            max = max.max(world_pos);
        }
        Some((min, max))
    }
}

impl crate::FirstClass for MeshComponent {
    const NAME: &'static str = "Mesh";
    const ALIASES: &'static [&'static str] = &["meshfilter", "meshrenderer"];
}

#[cfg(test)]
mod box_lightmap_tests;
#[cfg(test)]
mod material_runs_tests;
#[cfg(test)]
#[path = "primitives_tests.rs"]
mod primitives_tests;
#[cfg(test)]
mod revision_tests;
#[cfg(test)]
#[path = "winding_tests.rs"]
mod winding_tests;
