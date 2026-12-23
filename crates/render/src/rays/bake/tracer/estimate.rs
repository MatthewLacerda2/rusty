//! A GPU bake's peak memory, counted before anything is built; it errs high.

use super::super::super::build::Node;
use super::super::cuts::Cuts;
use super::super::paints;
use super::super::{BakeRunData, BakeTri, Corner};
use super::gather::paths::PathTexel;
use super::lamps::Lamp;
use super::packing::{Lit, Texel, MAX_CHUNK};
use super::sources::{EmitTri, Emitter};
use glam::Vec3;
use rusty_lighting::lightmap::{BakeMesh, BakeScene};

/// The driver's context and part-filled blocks: < 50 MB on an RTX 2060.
const DEVICE: u64 = 128 << 20;

/// Bytes, each buffer counted with its staging copy:
///
/// - `tree`: a triangle and its corners, two nodes a triangle (one fewer in fact); each run;
/// - `lights`: each light for both shaders; an emitter a glowing run, and its triangles;
/// - `texels`: a chunk each of the direct and gather passes: in, out and read back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VramEstimate {
    pub tree: u64,
    pub lights: u64,
    pub texels: u64,
    pub device: u64,
    pub denoiser: u64,
    /// The largest buffer, but for the nodes: their count is only bounded.
    pub largest: (&'static str, u64),
}

impl VramEstimate {
    pub fn of(scene: &BakeScene) -> Self {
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
        let chunk = MAX_CHUNK as u64;
        let one = |n: u64, one: usize| n * one as u64;
        let cuts = Cuts::bytes(scene) + paints::bytes(scene);
        let buffers = [
            ("triangles", one(tris, size_of::<BakeTri>())),
            ("cutout maps and shader colours", cuts),
            ("material runs", one(runs, size_of::<BakeRunData>())),
            ("lights", one(lamps.len() as u64, size_of::<Lamp>())),
            ("emitters", one(emitters, size_of::<Emitter>())),
            ("emitters' triangles", one(glowing, size_of::<EmitTri>())),
        ];
        let largest = buffers.into_iter().max_by_key(|b| b.1);
        Self {
            tree: size(tris, size_of::<BakeTri>())
                + size(tris, size_of::<[Corner; 3]>())
                + size(2 * tris, size_of::<Node>())
                + size(cuts, 1)
                + size(runs, size_of::<BakeRunData>()),
            lights: 2 * size(lamps.len() as u64, size_of::<Lamp>())
                + size(emitters, size_of::<Emitter>())
                + size(glowing, size_of::<EmitTri>()),
            texels: size(chunk, size_of::<Texel>())
                + size(chunk, size_of::<Lit>())
                + 2 * size(chunk, size_of::<PathTexel>()),
            device: DEVICE,
            denoiser: 0,
            largest: largest.unwrap_or_default(),
        }
    }

    pub fn peak(&self) -> u64 {
        self.tree + self.lights + self.texels + self.device + self.denoiser
    }

    /// Most first.
    pub fn rows(&self) -> [(&'static str, u64); 5] {
        let mut rows = [
            ("the scene's ray tree", self.tree),
            ("lights and emitters", self.lights),
            ("a pass's texels", self.texels),
            ("the driver", self.device),
            ("the denoiser", self.denoiser),
        ];
        rows.sort_by_key(|r| std::cmp::Reverse(r.1));
        rows
    }
}

/// Each traced run's triangles, and whether it glows.
fn run_triangles(mesh: &BakeMesh) -> impl Iterator<Item = (u64, bool)> + '_ {
    let end = mesh.indices.len() as u32;
    let starts = std::iter::once(0).chain(mesh.runs.iter().map(|r| r.end));
    (starts.zip(&mesh.runs))
        .filter(|(_, run)| run.is_traced())
        .map(move |(start, run)| {
            let count = run.end.min(end).saturating_sub(start).div_ceil(3);
            (u64::from(count), run.emissive != Vec3::ZERO)
        })
}
