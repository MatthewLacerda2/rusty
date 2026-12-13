//! The bake's pass seam on the GPU (`rt/bake_direct.wgsl`): validity, direct light and
//! shadowmask; no indirect light yet.

mod dispatch;
mod lamps;
mod packing;

use dispatch::Direct;
use packing::Texel;
use rusty_lighting::lightmap::{
    BakeScene, BakeTexels, ChartLight, PassAsk, PassProgress, PassTracer, TexelLight,
};
use rusty_scene::lighting::settings::BakeSettings;

/// GPU against CPU direct light, `(mean, worst)` texel over the peak luminance: two CPU seeds
/// differ by (0.0072, 0.092) at 64 samples (`tests`); lavapipe.
pub const DIRECT_TOLERANCE: (f32, f32) = (0.01, 0.15);

pub struct GpuTracer {
    direct: Direct,
    texels: Option<BakeTexels>,
    light: Option<Vec<Vec<TexelLight>>>,
    failed: Option<String>,
}

impl GpuTracer {
    pub fn new(
        gpu: (&wgpu::Device, &wgpu::Queue),
        scene: &BakeScene,
        settings: &BakeSettings,
    ) -> Result<Self, String> {
        Ok(Self {
            direct: Direct::new(gpu, scene, settings)?,
            texels: None,
            light: None,
            failed: None,
        })
    }

    /// Why the GPU stopped the bake.
    pub fn failure(&self) -> Option<&str> {
        self.failed.as_deref()
    }

    /// The tests' way in.
    pub fn trace(&self, texels: &[(u32, rusty_lighting::lightmap::TexelPoint)]) -> Vec<TexelLight> {
        let texels: Vec<Texel> = texels.iter().map(|&(m, p)| texel(m, p)).collect();
        let traced = self.direct.trace(&texels, &|| false);
        traced.unwrap_or_else(|e| panic!("{e}")).unwrap_or_default()
    }

    fn light(&mut self, texels: &BakeTexels, progress: PassProgress) -> Option<()> {
        if self.light.is_some() {
            return Some(());
        }
        let mut flat = Vec::new();
        for (c, chart) in texels.charts.iter().enumerate() {
            let Ok(mesh) = u32::try_from(texels.meshes[c]) else {
                self.failed = Some(format!("mesh {} is past the GPU's u32", texels.meshes[c]));
                return None;
            };
            flat.extend(chart.iter().map(|&p| texel(mesh, p)));
        }
        let mut lit = match self.direct.trace(&flat, &|| progress.is_cancelled()) {
            Ok(lit) => lit?.into_iter(),
            Err(e) => {
                self.failed = Some(e);
                return None;
            }
        };
        let charts = texels.charts.iter();
        self.light = Some(
            charts
                .map(|c| lit.by_ref().take(c.len()).collect())
                .collect(),
        );
        Some(())
    }
}

fn texel(mesh: u32, p: rusty_lighting::lightmap::TexelPoint) -> Texel {
    Texel {
        position: p.position.to_array(),
        mesh,
        normal: p.normal.to_array(),
        index: p.index,
    }
}

impl PassTracer for GpuTracer {
    fn begin(&mut self, texels: BakeTexels) {
        self.texels = Some(texels);
        self.light = None;
    }

    fn pass(&mut self, ask: PassAsk, progress: PassProgress, out: &ChartLight) -> Option<()> {
        let texels = self.texels.take()?;
        if progress.is_cancelled() {
            return None;
        }
        for (c, chart) in texels.charts.iter().enumerate() {
            let traced = (0..chart.len()).filter(|&i| ask.step.of(texels.sees(c, i)) > 0);
            progress.advance(traced.count() as u64);
        }
        if ask.wants_light() {
            self.light(&texels, progress)?;
            let light = self.light.as_ref()?;
            for (c, chart) in texels.charts.iter().enumerate() {
                out(c, chart.clone(), light[c].clone());
            }
        }
        if ask.last {
            self.light = None;
        } else {
            self.texels = Some(texels);
        }
        Some(())
    }
}

/// The progressive bake on the GPU, on a device made for it: a dev hook.
#[cfg(feature = "dev")]
pub fn bake_progressive_gpu(
    scene: &BakeScene,
    settings: &BakeSettings,
    progress: &rusty_lighting::lightmap::BakeProgress,
    (view, sink): (
        Option<rusty_lighting::lightmap::BakeView>,
        &mut dyn rusty_lighting::lightmap::PassSink,
    ),
) -> Result<Option<Vec<rusty_lighting::lightmap::Lightmap>>, String> {
    let (device, queue) = pollster::block_on(crate::setup::headless::bake_device())
        .ok_or_else(|| "no GPU adapter for the bake".to_owned())?;
    let mut tracer = GpuTracer::new((&device, &queue), scene, settings)?;
    let maps = rusty_lighting::lightmap::bake_progressive_with(
        scene,
        settings,
        progress,
        (view, sink),
        &mut tracer,
    );
    match tracer.failed.take() {
        Some(e) => Err(e),
        None => Ok(maps),
    }
}

#[cfg(test)]
mod compare;
#[cfg(test)]
mod gpu_tests;
#[cfg(test)]
mod rng_gpu_tests;
#[cfg(test)]
mod scenes;
#[cfg(test)]
mod seam_gpu_tests;
#[cfg(test)]
mod tests;
