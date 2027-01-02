//! The bake's pass seam on the GPU: validity, direct light and shadowmask
//! (`rt/bake_direct.wgsl`), traced once, at the first pass; then each pass's paths
//! (`rt/bake_gather.wgsl`), every texel keeping its stream and sums between passes.

mod chunk;
mod direct;
mod dispatch;
pub mod estimate;
mod gather;
mod lamps;
mod packing;
mod passes;
mod sources;
mod tolerance;

use direct::Direct;
use dispatch::Bake;
use gather::paths::PathTexel;
use gather::Gather;
use packing::Texel;
use rusty_lighting::lightmap::{source_table, BakeScene, BakeTexels, TexelLight, TexelPoint};
use rusty_scene::lighting::settings::BakeSettings;

use super::BakeTree;

pub use tolerance::{DIRECT_TOLERANCE, INDIRECT_TOLERANCE};

pub struct GpuTracer {
    bake: Bake,
    direct: Direct,
    gather: Gather,
    settings: BakeSettings,
    texels: Option<BakeTexels>,
    light: Option<Vec<Vec<(TexelLight, PathTexel)>>>,
    failed: Option<String>,
}

impl GpuTracer {
    pub fn new(
        gpu: (&wgpu::Device, &wgpu::Queue),
        scene: &BakeScene,
        settings: &BakeSettings,
    ) -> Result<Self, String> {
        let table = source_table(scene);
        let bake = Bake::new(gpu, &BakeTree::with_emitters(scene, &table.run_emitters))?;
        let picked = sources::picked(scene, &table);
        // A driver takes a second or more to compile each half's pipeline.
        let (direct, gather) = std::thread::scope(|s| {
            let gather = s.spawn(|| Gather::new(&bake, settings, &picked));
            let direct = Direct::new(&bake, (scene, settings), &picked.lamps);
            (direct, gather.join())
        });
        Ok(Self {
            direct,
            gather: gather.unwrap_or_else(|panic| std::panic::resume_unwind(panic)),
            bake,
            settings: *settings,
            texels: None,
            light: None,
            failed: None,
        })
    }

    /// Why the GPU stopped the bake.
    pub fn failure(&self) -> Option<&str> {
        self.failed.as_deref()
    }

    /// The tests' way in: each texel's direct half.
    pub fn trace(&self, texels: &[(u32, TexelPoint)]) -> Vec<TexelLight> {
        let texels: Vec<Texel> = texels.iter().map(|&(m, p)| texel(m, p)).collect();
        let traced = self.direct.trace(&self.bake, &texels, &|| false);
        traced.unwrap_or_else(|e| panic!("{e}")).unwrap_or_default()
    }

    /// The tests' way in: each texel's finished light, as `lightmap::traced_texels` draws it.
    pub fn traced(&mut self, texels: &[(u32, TexelPoint)]) -> Vec<TexelLight> {
        let direct = self.trace(texels);
        let mut paths: Vec<PathTexel> = (texels.iter())
            .map(|&(m, p)| PathTexel::of(&texel(m, p)))
            .collect();
        let s = &self.settings;
        let (samples, per_pass) = (s.samples.max(1), s.samples_per_pass.max(1));
        let mut done = 0;
        while done < samples {
            let count = per_pass.min(samples - done);
            for (p, d) in paths.iter_mut().zip(&direct) {
                p.paths = if d.valid { count } else { 0 };
            }
            let traced = self.gather.trace(&self.bake, &mut paths, &|| false);
            traced.unwrap_or_else(|e| panic!("{e}"));
            done += count;
        }
        let light = |(d, p): (&TexelLight, &PathTexel)| finished(*d, p, s.samples);
        direct.iter().zip(&paths).map(light).collect()
    }
}

/// `direct` with its paths' indirect light over `n` samples.
fn finished(direct: TexelLight, paths: &PathTexel, n: u32) -> TexelLight {
    if !direct.valid {
        return direct;
    }
    let (indirect, indirect_dir) = paths.mean(n);
    TexelLight {
        indirect,
        indirect_dir,
        ..direct
    }
}

fn texel(mesh: u32, p: TexelPoint) -> Texel {
    Texel {
        position: p.position.to_array(),
        mesh,
        normal: p.normal.to_array(),
        index: p.index,
    }
}

#[cfg(test)]
mod compare;
#[cfg(test)]
pub(super) mod cornell;
#[cfg(test)]
mod estimate_tests;
#[cfg(test)]
mod finish_gpu_tests;
#[cfg(test)]
mod glow_gpu_tests;
#[cfg(test)]
mod gpu_tests;
#[cfg(test)]
mod indirect_gpu_tests;
#[cfg(test)]
mod pages_gpu_tests;
#[cfg(test)]
mod rng_gpu_tests;
#[cfg(test)]
mod scenes;
#[cfg(test)]
mod seam_gpu_tests;
#[cfg(test)]
mod skins_gpu_tests;
#[cfg(test)]
mod tests;
