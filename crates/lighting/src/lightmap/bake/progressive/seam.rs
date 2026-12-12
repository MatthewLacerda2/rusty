//! Plain data, one call a pass; `cpu` is the default tracer.

use super::super::super::progress::BakeProgress;
use super::super::super::raster::TexelPoint;
use super::super::super::trace::TexelLight;
use super::super::pool::BATCH;
use super::schedule::PassSamples;

/// Texels per entry of [`BakeTexels::seen`].
pub const VIEW_BATCH: usize = BATCH;

#[derive(Debug)]
pub struct BakeTexels {
    pub charts: Vec<Vec<TexelPoint>>,
    /// Indices in `BakeScene::meshes`, seeding the samples.
    pub meshes: Vec<u64>,
    /// Per chart and [`VIEW_BATCH`] texels, whether a bake view sees them: they take
    /// [`PassSamples::seen`].
    pub seen: Option<Vec<Vec<bool>>>,
}

impl BakeTexels {
    pub fn sees(&self, c: usize, i: usize) -> bool {
        let seen = self.seen.as_ref().and_then(|s| s.get(c));
        seen.and_then(|s| s.get(i / VIEW_BATCH))
            .copied()
            .unwrap_or(false)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PassAsk {
    pub done: PassSamples,
    /// None on a shown pass, which only resolves what is held.
    pub step: PassSamples,
    /// The final light; the tracer may drop its texels after.
    pub last: bool,
    pub show: bool,
}

impl PassAsk {
    pub fn wants_light(&self) -> bool {
        self.show || self.last
    }
}

/// A chart's index, points and light, in [`BakeTexels::charts`]' order; from any thread.
pub type ChartLight<'a> = dyn Fn(usize, Vec<TexelPoint>, Vec<TexelLight>) + Sync + 'a;

pub trait PassTracer {
    fn begin(&mut self, texels: BakeTexels);

    /// Hands every chart to `out` once when [`PassAsk::wants_light`]; advances `progress` per
    /// texel; `None` once cancelled.
    fn pass(&mut self, ask: PassAsk, progress: &BakeProgress, out: &ChartLight) -> Option<()>;
}
