//! The bake's material runs, every mesh's in one list.

use super::RUN;
use rusty_lighting::lightmap::{BakeMesh, BakeRun, BakeScene, Skin, Tri, NO_EMITTER};

/// `rt/bake.wgsl`'s `RUN_*`.
pub(super) const TWO_SIDED: u32 = 1;
pub(super) const MULTIPLIES: u32 = 2;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct BakeRunData {
    pub albedo: [f32; 3],
    pub flags: u32,
    pub emission: [f32; 3],
    /// Its place in `lightmap::SourceTable::emitters`, or `lightmap::NO_EMITTER`.
    pub emitter: u32,
    pub opacity: f32,
    pub cutoff: f32,
    /// Its place in `Cuts::words`, or `NO_CUT`.
    pub cut: u32,
    /// Its first triangle's `BakeTri::tri`.
    pub first: u32,
    /// Its place in `Cuts::words`, or `NO_PAINT`.
    pub paint: u32,
    pad: [u32; 3],
}

/// Each mesh's first run, and the runs.
pub(super) fn flat(
    scene: &BakeScene,
    soup: &[Tri],
    run_emitters: &[Vec<u32>],
    (cuts, paints): (&[Vec<u32>], &[Vec<u32>]),
) -> (Vec<u32>, Vec<BakeRunData>) {
    let mut base = Vec::with_capacity(scene.meshes.len());
    let mut runs = Vec::new();
    for (m, mesh) in scene.meshes.iter().enumerate() {
        base.push(runs.len() as u32);
        runs.extend(run_data(mesh, run_emitters.get(m), (&cuts[m], &paints[m])));
    }
    assert!(runs.len() <= RUN as usize, "a bake's runs fit the run bits");
    for (i, t) in soup.iter().enumerate().rev() {
        let run = scene.meshes[t.mesh as usize].run_index(t.first);
        runs[base[t.mesh as usize] as usize + run].first = i as u32;
    }
    (base, runs)
}

fn run_data<'a>(
    mesh: &'a BakeMesh,
    emitters: Option<&'a Vec<u32>>,
    (cuts, paints): (&'a [u32], &'a [u32]),
) -> impl Iterator<Item = BakeRunData> + 'a {
    let emitter = move |r: usize| emitters.and_then(|e| e.get(r).copied());
    let data = move |(r, run): (usize, &BakeRun)| {
        let (opacity, multiplies) = match run.skin {
            Skin::Pane {
                opacity,
                multiplies,
            } => (opacity, multiplies),
            Skin::Solid | Skin::Cut(_) => (0.0, false),
        };
        let cutoff = match &run.skin {
            Skin::Cut(cut) => cut.cutoff,
            Skin::Solid | Skin::Pane { .. } => 0.0,
        };
        BakeRunData {
            albedo: run.albedo.to_array(),
            emission: run.emissive.to_array(),
            emitter: emitter(r).unwrap_or(NO_EMITTER),
            flags: (u32::from(run.two_sided) * TWO_SIDED) | (u32::from(multiplies) * MULTIPLIES),
            opacity,
            cutoff,
            cut: cuts[r],
            first: 0,
            paint: paints[r],
            pad: [0; 3],
        }
    };
    mesh.runs.iter().enumerate().map(data)
}
