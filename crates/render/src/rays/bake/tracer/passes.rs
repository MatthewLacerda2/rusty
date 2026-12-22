//! The tracer behind the seam: the direct half traced at a bake's first pass, then each pass's
//! paths of the texels it asks for.

use super::gather::paths::PathTexel;
use super::{finished, texel, GpuTracer};
use rusty_lighting::lightmap::{
    BakeTexels, ChartLight, PassAsk, PassProgress, PassTracer, TexelLight,
};

impl GpuTracer {
    /// The direct half of every texel, once: it also says which texels take paths.
    fn direct(&mut self, texels: &BakeTexels, progress: PassProgress) -> Option<()> {
        let mut flat = Vec::new();
        for (c, chart) in texels.charts.iter().enumerate() {
            let Ok(mesh) = u32::try_from(texels.meshes[c]) else {
                self.failed = Some(format!("mesh {} is past the GPU's u32", texels.meshes[c]));
                return None;
            };
            flat.extend(chart.iter().map(|&p| texel(mesh, p)));
        }
        let traced = self
            .direct
            .trace(&self.bake, &flat, &|| progress.is_cancelled());
        let mut lit = match traced {
            Ok(lit) => lit?.into_iter().zip(flat.iter().map(PathTexel::of)),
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

    /// This pass's paths of every valid texel it asks for, a chunk at a time.
    fn gather(&mut self, texels: &BakeTexels, ask: PassAsk, progress: PassProgress) -> Option<()> {
        let mut light = self.light.take()?;
        let chunk = self.gather.chunk;
        let mut batch = Batch::default();
        let mut traced = Ok(());
        'texels: for c in 0..light.len() {
            for i in 0..light[c].len() {
                let n = ask.step.of(texels.sees(c, i));
                let (direct, p) = &light[c][i];
                if n > 0 && direct.valid {
                    batch.at.push((c, i));
                    batch.paths.push(PathTexel { paths: n, ..*p });
                }
                if batch.at.len() == chunk {
                    traced = self.flush(&mut batch, &mut light, progress);
                    if traced.is_err() {
                        break 'texels;
                    }
                }
            }
        }
        if traced.is_ok() {
            traced = self.flush(&mut batch, &mut light, progress);
        }
        self.light = Some(light);
        traced.map_err(|failure| self.failed = failure).ok()
    }

    /// Traces `batch` into `light`; `Err(None)` once cancelled, `Err(Some(why))` on a failure.
    fn flush(
        &self,
        batch: &mut Batch,
        light: &mut [Vec<(TexelLight, PathTexel)>],
        progress: PassProgress,
    ) -> Result<(), Option<String>> {
        let done = self
            .gather
            .trace(&self.bake, &mut batch.paths, &|| progress.is_cancelled());
        for (&(c, i), p) in batch.at.iter().zip(&batch.paths) {
            light[c][i].1 = *p;
        }
        batch.at.clear();
        batch.paths.clear();
        match done {
            Ok(Some(())) => Ok(()),
            Ok(None) => Err(None),
            Err(e) => Err(Some(e)),
        }
    }
}

/// Texels on their way to one gather chunk, and where each came from.
#[derive(Default)]
struct Batch {
    at: Vec<(usize, usize)>,
    paths: Vec<PathTexel>,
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
        if self.light.is_none() {
            self.direct(&texels, progress)?;
        }
        self.gather(&texels, ask, progress)?;
        for (c, chart) in texels.charts.iter().enumerate() {
            let traced = (0..chart.len()).filter(|&i| ask.step.of(texels.sees(c, i)) > 0);
            progress.advance(traced.count() as u64);
        }
        if ask.wants_light() {
            let light = self.light.as_ref()?;
            progress.each_chart(texels.charts.len(), |c| {
                let n = |i: usize| match ask.last {
                    true => self.settings.samples,
                    false => {
                        let seen = texels.sees(c, i);
                        ask.done.of(seen) + ask.step.of(seen)
                    }
                };
                let lit = (light[c].iter().enumerate())
                    .map(|(i, (d, p))| finished(*d, p, n(i)))
                    .collect();
                out(c, texels.charts[c].clone(), lit);
            })?;
        }
        if ask.last {
            self.light = None;
        } else {
            self.texels = Some(texels);
        }
        Some(())
    }
}
