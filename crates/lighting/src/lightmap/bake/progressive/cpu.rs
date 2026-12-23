//! The CPU tracer behind the seam: each pass's texels run through `trace::Tracer` on the worker
//! pool, the view's batches first, each texel keeping its paths between passes.

use super::super::super::trace::Tracer;
use super::super::pool;
use super::seam::{BakeTexels, ChartLight, PassAsk, PassProgress, PassTracer};
use super::texel::{fresh, Charts, Texel, Work};
use rusty_scene::lighting::settings::BakeSettings;

pub(in crate::lightmap) struct CpuPasses<'a> {
    tracer: Tracer<'a>,
    settings: &'a BakeSettings,
    threads: usize,
    charts: Charts,
    texels: BakeTexels,
}

impl<'a> CpuPasses<'a> {
    pub fn new(tracer: Tracer<'a>, settings: &'a BakeSettings, threads: usize) -> Self {
        let texels = BakeTexels {
            charts: Vec::new(),
            meshes: Vec::new(),
            seen: None,
        };
        Self {
            tracer,
            settings,
            threads,
            charts: Vec::new(),
            texels,
        }
    }
}

impl PassTracer for CpuPasses<'_> {
    fn begin(&mut self, mut texels: BakeTexels) {
        let points = std::mem::take(&mut texels.charts);
        self.charts = fresh(points, &texels.meshes, self.settings.seed);
        self.texels = texels;
    }

    fn pass(&mut self, ask: PassAsk, progress: PassProgress, out: &ChartLight) -> Option<()> {
        let work = Work {
            tracer: &self.tracer,
            settings: self.settings,
            done: ask.done,
            step: ask.step,
            last: ask.last,
            show: ask.show,
        };
        let texels = &self.texels;
        let first = |c: usize, b: usize| texels.sees(c, b * pool::BATCH);
        let trace = |c: usize, b: usize, batch: &mut [Texel]| {
            let (mesh, seen) = (texels.meshes[c], first(c, b));
            let traced = match ask.step.of(seen) > 0 {
                true => batch.len(),
                false => 0,
            };
            if traced > 0 {
                progress.batch_started(c);
            }
            let light = batch
                .iter_mut()
                .filter_map(|t| work.texel(mesh, seen, t))
                .collect();
            if traced > 0 {
                progress.batch_finished(c, batch.len());
            }
            (light, traced as u64)
        };
        let finish = |c: usize, charts: Vec<Vec<Texel>>, light| {
            if !ask.wants_light() {
                return charts;
            }
            out(c, charts.iter().flatten().map(|t| t.point).collect(), light);
            match ask.last {
                true => Vec::new(),
                false => charts,
            }
        };
        let charts = std::mem::take(&mut self.charts);
        let order = progress.order();
        let charts = (charts, &order[..]);
        self.charts =
            pool::run_batched(charts, self.threads, progress.bake(), &first, trace, finish)?;
        Some(())
    }
}
