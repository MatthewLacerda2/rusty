use glam::{Vec2, Vec3};

pub use super::lights::{BakeLight, LightShape};
use rusty_components::mesh::Vertex;
use rusty_components::{ReceiveGi, ShadowCasting};
use rusty_scene::Scene;

/// As in Unity, `Off` is seen by bounce rays but blocks nothing; `ShadowsOnly` blocks light and is
/// seen by nothing.
#[derive(Clone, Debug)]
pub struct BakeMesh {
    pub entity: u32,
    pub positions: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    pub lightmap_uvs: Vec<Vec2>,
    pub colors: Vec<[u8; 4]>,
    pub indices: Vec<u32>,
    pub runs: Vec<BakeRun>,
    pub cast_shadows: ShadowCasting,
    pub scale_in_lightmap: f32,
    pub receive_gi: ReceiveGi,
    /// Its entity's own light in [`BakeScene::lights`], which it never shades.
    pub lamp: Option<u32>,
}

impl Default for BakeMesh {
    fn default() -> Self {
        Self {
            entity: 0,
            positions: Vec::new(),
            normals: Vec::new(),
            lightmap_uvs: Vec::new(),
            colors: Vec::new(),
            indices: Vec::new(),
            runs: Vec::new(),
            cast_shadows: ShadowCasting::default(),
            scale_in_lightmap: 1.0,
            receive_gi: ReceiveGi::Lightmaps,
            lamp: None,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct BakeRun {
    pub end: u32,
    pub albedo: Vec3,
    pub emissive: Vec3,
    /// A Transparent run neither blocks nor bounces, but still emits and receives its share of
    /// the lightmap.
    pub occludes: bool,
    /// Drawn on both sides: its back bounces and emits as its front does.
    pub two_sided: bool,
}

impl BakeRun {
    pub fn emits(&self) -> bool {
        self.emissive.max_element() > 0.0 && self.emissive.is_finite()
    }
}

impl BakeMesh {
    pub fn receives_lightmap(&self) -> bool {
        let probes = self.receive_gi == ReceiveGi::LightProbes || self.scale_in_lightmap <= 0.0;
        self.cast_shadows.is_visible() && !probes
    }

    pub fn texel_density(&self, edge: u32) -> Option<f32> {
        super::raster::world_per_uv(&self.surface()).map(|w| edge as f32 / w)
    }

    pub fn color_at(&self, vertex: usize) -> [u8; 4] {
        self.colors.get(vertex).copied().unwrap_or(Vertex::WHITE)
    }

    pub fn run_at(&self, index: u32) -> &BakeRun {
        &self.runs[self.run_index(index)]
    }

    pub fn run_index(&self, index: u32) -> usize {
        let k = self.runs.partition_point(|r| r.end <= index);
        k.min(self.runs.len() - 1)
    }
}

/// Colour maps are averaged in linear light; data maps (occlusion) raw.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MapEncoding {
    Colour,
    Data,
}

#[derive(Clone, Debug, Default)]
pub struct BakeScene {
    pub meshes: Vec<BakeMesh>,
    pub lights: Vec<BakeLight>,
    pub sky: rusty_scene::AmbientRadiance,
    pub diffuse: rusty_scene::lighting::DiffuseModel,
    pub shadowmask: super::lights::MaskChannels,
}

impl BakeScene {
    /// A baked mesh occludes, bounces and emits even without a lightmap; SSIL skips its
    /// emission once baked.
    pub fn takes_mesh(scene: &Scene, id: u32) -> bool {
        rusty_scene::lighting::lightmap_set::bakes_mesh(scene, id)
    }
}
