//! Plain data, one call a pass; `cpu` is the default tracer.

use super::super::super::progress::BakeProgress;
use super::super::super::raster::TexelPoint;
use super::super::super::trace::TexelLight;
use super::super::largest;
use super::super::pool::BATCH;
use super::schedule::PassSamples;

/// Texels per [`BakeTexels::seen`] entry.
pub const VIEW_BATCH: usize = BATCH;

#[derive(Debug)]
pub struct BakeTexels {
    pub charts: Vec<Vec<TexelPoint>>,
    /// In `BakeScene::meshes`; seeds the samples.
    pub meshes: Vec<u64>,
    /// Per chart and batch: a view sees it, so it takes [`PassSamples::seen`].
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
    /// The final light: its texels may go.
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
pub struct PassProgress<'a> {
    bake: &'a BakeProgress,
    /// Lightmap edges, a chart each.
    sizes: &'a [u32],
}

impl<'a> PassProgress<'a> {
    pub(in crate::lightmap) fn new(bake: &'a BakeProgress, sizes: &'a [u32]) -> Self {
        Self { bake, sizes }
    }

    pub(in crate::lightmap) fn bake(&self) -> &'a BakeProgress {
        self.bake
    }

    pub(super) fn order(&self) -> Vec<usize> {
        largest::largest_first(self.sizes)
    }

    pub fn advance(&self, texels: u64) {
        self.bake.advance(texels);
    }

    pub fn batch_started(&self, chart: usize) {
        self.bake.batch_started(chart);
    }

    /// Times, not counts, a batch begun on this thread.
    pub fn batch_finished(&self, chart: usize, texels: usize) {
        self.bake.batch_finished(chart, texels);
    }

    pub fn is_cancelled(&self) -> bool {
        self.bake.is_cancelled()
    }

    /// `finish` each chart on every core, largest first; `None` once cancelled.
    pub fn each_chart(&self, charts: usize, finish: impl Fn(usize) + Sync) -> Option<()> {
        debug_assert_eq!(charts, self.sizes.len());
        largest::finish_charts(self.sizes, super::workers(), self.bake, finish)
    }
}

/// A chart's index, points and light, in [`BakeTexels::charts`]' order; from any thread.
pub type ChartLight<'a> = dyn Fn(usize, Vec<TexelPoint>, Vec<TexelLight>) + Sync + 'a;

pub trait PassTracer {
    fn begin(&mut self, texels: BakeTexels);

    /// Hands every chart to `out` once if [`PassAsk::wants_light`]; counts by
    /// [`PassProgress::advance`]; `None` once cancelled.
    fn pass(&mut self, ask: PassAsk, progress: PassProgress, out: &ChartLight) -> Option<()>;
}
