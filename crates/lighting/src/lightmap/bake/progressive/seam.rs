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
    /// None on a shown pass: it resolves what is held.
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

/// A tracer's view of the bake's [`BakeProgress`].
#[derive(Clone, Copy, Debug)]
pub struct PassProgress<'a>(&'a BakeProgress);

impl<'a> PassProgress<'a> {
    pub(in crate::lightmap) fn new(progress: &'a BakeProgress) -> Self {
        Self(progress)
    }

    pub(in crate::lightmap) fn bake(&self) -> &'a BakeProgress {
        self.0
    }

    pub fn advance(&self, texels: u64) {
        self.0.advance(texels);
    }

    pub fn batch_started(&self, chart: usize) {
        self.0.batch_started(chart);
    }

    /// Times a batch begun on this thread; [`Self::advance`] counts it.
    pub fn batch_finished(&self, chart: usize, texels: usize) {
        self.0.batch_finished(chart, texels);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.is_cancelled()
    }
}

/// A chart's index, points and light, in [`BakeTexels::charts`]' order; from any thread.
pub type ChartLight<'a> = dyn Fn(usize, Vec<TexelPoint>, Vec<TexelLight>) + Sync + 'a;

pub trait PassTracer {
    fn begin(&mut self, texels: BakeTexels);

    /// Hands every chart to `out` once when [`PassAsk::wants_light`]; counts texels
    /// through [`PassProgress::advance`]; `None` once cancelled.
    fn pass(&mut self, ask: PassAsk, progress: PassProgress, out: &ChartLight) -> Option<()>;
}
