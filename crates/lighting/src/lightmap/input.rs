use std::sync::Arc;

use glam::{Vec2, Vec3, Vec4};

pub use super::lights::{BakeLight, LightShape};
use super::paint::Paint;
use super::skin::Skin;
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
    /// UV0, only where a Cutout run or a surface shader reads it.
    pub uvs: Vec<Vec2>,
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
            uvs: Vec::new(),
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

#[derive(Clone, Debug)]
pub struct BakeRun {
    pub end: u32,
    pub albedo: Vec3,
    pub vertex_colors: bool,
    pub emissive: Vec3,
    /// What a light's own mesh is drawn as.
    pub unlit: Option<Unlit>,
    /// A Transparent run does not, but still tints, emits and receives its lightmap.
    pub occludes: bool,
    /// Its back bounces and emits too.
    pub two_sided: bool,
    pub skin: Skin,
    pub paint: Option<Arc<Paint>>,
}

#[derive(Clone, Copy, Debug)]
pub struct Unlit {
    pub colour: Vec3,
    /// Its blend's share.
    pub added: f32,
}

impl Default for BakeRun {
    fn default() -> Self {
        Self {
            end: 0,
            albedo: Vec3::ONE,
            vertex_colors: false,
            emissive: Vec3::ZERO,
            unlit: None,
            occludes: true,
            two_sided: false,
            skin: Skin::Solid,
            paint: None,
        }
    }
}

impl BakeRun {
    /// Takes some of the light that crosses it.
    pub fn tints(&self) -> bool {
        !self.occludes && self.skin.opacity() > 0.0
    }

    pub fn is_traced(&self) -> bool {
        self.occludes || self.emits() || self.tints()
    }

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

    pub(super) fn color_at(&self, vertex: usize) -> [u8; 4] {
        self.colors.get(vertex).copied().unwrap_or(Vertex::WHITE)
    }

    /// As drawn.
    pub fn corner_color(&self, first: u32, k: u32) -> [u8; 4] {
        match self.run_at(first).vertex_colors {
            true => self.color_at(self.indices[(first + k) as usize] as usize),
            false => Vertex::WHITE,
        }
    }

    pub(crate) fn color_between(&self, first: u32, u: f32, v: f32) -> Vec4 {
        if self.colors.is_empty() {
            return Vec4::ONE;
        }
        let color = |k: u32| Vec4::from(self.corner_color(first, k).map(f32::from)) / 255.0;
        (1.0 - u - v) * color(0) + u * color(1) + v * color(2)
    }

    pub(crate) fn albedo_at(&self, first: u32, u: f32, v: f32) -> Vec3 {
        match self.paint_at(first) {
            Some((paint, nth)) => paint.albedo(nth, u, v),
            None => self.run_at(first).albedo * self.color_between(first, u, v).truncate(),
        }
    }

    pub(crate) fn emission_at(&self, first: u32, u: f32, v: f32) -> Vec3 {
        let run = self.run_at(first);
        match self.paint_at(first) {
            _ if !run.emits() => Vec3::ZERO,
            Some((paint, nth)) => paint.emission(nth, u, v),
            None => run.emissive,
        }
    }

    pub fn run_at(&self, index: u32) -> &BakeRun {
        &self.runs[self.run_index(index)]
    }

    pub(super) fn run_start(&self, run: usize) -> u32 {
        run.checked_sub(1).map_or(0, |r| self.runs[r].end)
    }

    pub(super) fn paint_at(&self, first: u32) -> Option<(&Arc<Paint>, u32)> {
        let run = self.run_index(first);
        let paint = self.runs[run].paint.as_ref()?;
        Some((paint, (first - self.run_start(run)) / 3))
    }

    pub fn run_index(&self, index: u32) -> usize {
        let k = self.runs.partition_point(|r| r.end <= index);
        k.min(self.runs.len() - 1)
    }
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
