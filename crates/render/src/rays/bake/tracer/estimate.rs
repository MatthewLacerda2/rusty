//! A GPU bake's peak memory, counted before anything is built; it errs high.

use super::super::super::build::Node;
use super::super::{BakeRunData, BakeTri};
use super::gather::paths::{settings_chunk, PathTexel};
use super::lamps::Lamp;
use super::packing::{chunk, params, Lit, Texel};
use super::sources::{EmitTri, Emitter};
use glam::Vec3;
use rusty_lighting::lightmap::{BakeMesh, BakeScene};
use rusty_scene::lighting::settings::BakeSettings;

/// The driver's context and the unfilled ends of the allocator's blocks: a guess held high.
const DEVICE: u64 = 256 << 20;

/// Bytes by what holds them, each buffer counted beside the staging copy it is uploaded through:
///
/// - `tree`: a triangle and its normals, two nodes a triangle (one fewer in fact); each run;
/// - `lights`: each light for both shaders; an emitter a glowing run, and its triangles;
/// - `texels`: a chunk each of the direct and gather passes: in, out and read back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VramEstimate {
    pub tree: u64,
    pub lights: u64,
    pub texels: u64,
    pub device: u64,
}

impl VramEstimate {
    pub fn of(scene: &BakeScene, settings: &BakeSettings) -> Self {
        let size = |n: u64, one: usize| 2 * n.max(1) * one as u64;
        let (mut tris, mut runs) = (0, 0);
        let (mut emitters, mut glowing) = (0, 0);
        for mesh in &scene.meshes {
            runs += mesh.runs.len() as u64;
            for (triangles, glows) in run_triangles(mesh) {
                tris += triangles;
                emitters += u64::from(glows);
                glowing += triangles * u64::from(glows);
            }
        }
        let lamps: Vec<Lamp> = scene.lights.iter().map(|l| Lamp::of(l, true)).collect();
        let direct = chunk(&lamps, params(scene, settings).strata) as u64;
        let gather = settings_chunk(settings) as u64;
        Self {
            tree: size(tris, size_of::<BakeTri>())
                + size(tris, size_of::<[f32; 9]>())
                + size(2 * tris, size_of::<Node>())
                + size(runs, size_of::<BakeRunData>()),
            lights: 2 * size(lamps.len() as u64, size_of::<Lamp>())
                + size(emitters, size_of::<Emitter>())
                + size(glowing, size_of::<EmitTri>()),
            texels: size(direct, size_of::<Texel>())
                + size(direct, size_of::<Lit>())
                + 2 * size(gather, size_of::<PathTexel>()),
            device: DEVICE,
        }
    }

    pub fn peak(&self) -> u64 {
        self.tree + self.lights + self.texels + self.device
    }

    /// Most first.
    pub fn rows(&self) -> [(&'static str, u64); 4] {
        let mut rows = [
            ("the scene's ray tree", self.tree),
            ("lights and emitters", self.lights),
            ("a pass's texels", self.texels),
            ("the driver", self.device),
        ];
        rows.sort_by_key(|r| std::cmp::Reverse(r.1));
        rows
    }
}

/// Each occluding run's triangles, and whether it glows.
fn run_triangles(mesh: &BakeMesh) -> impl Iterator<Item = (u64, bool)> + '_ {
    let end = mesh.indices.len() as u32;
    let starts = std::iter::once(0).chain(mesh.runs.iter().map(|r| r.end));
    (starts.zip(&mesh.runs))
        .filter(|(_, run)| run.occludes)
        .map(move |(start, run)| {
            let count = run.end.min(end).saturating_sub(start).div_ceil(3);
            (u64::from(count), run.emissive != Vec3::ZERO)
        })
}
