use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};
use std::thread;

mod cpu;
pub(in crate::lightmap) mod schedule;
mod seam;
mod texel;

use super::super::input::BakeScene;
use super::super::progress::BakeProgress;
use super::super::raster::TexelPoint;
use super::super::rays::Rays;
use super::super::trace::{TexelLight, Tracer};
use super::denoise::Cleaner;
use super::view::BakeView;
use super::{layout, lightmap, note_buried, receivers, triangles, BakeSettings, Layout, Lightmap};
use cpu::CpuPasses;
use schedule::steps;
pub use schedule::PassSamples;
pub use seam::{BakeTexels, ChartLight, PassAsk, PassProgress, PassTracer, VIEW_BATCH};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pass {
    pub done: u32,
    pub passes: u32,
    pub samples: u32,
    pub view: u32,
    pub target: u32,
}

pub trait PassSink {
    fn wants(&self) -> bool {
        true
    }
    fn pass(&mut self, pass: Pass, maps: Vec<Lightmap>);
}

impl<F: FnMut(Pass, Vec<Lightmap>)> PassSink for F {
    fn pass(&mut self, pass: Pass, maps: Vec<Lightmap>) {
        self(pass, maps);
    }
}

/// The progressive bake on the CPU tracer.
pub fn bake_progressive(
    scene: &BakeScene,
    settings: &BakeSettings,
    progress: &BakeProgress,
    view: Option<BakeView>,
    sink: &mut dyn PassSink,
) -> Option<Vec<Lightmap>> {
    progressive_on(scene, settings, progress, (view, workers()), sink)
}

/// The progressive bake with `tracer` tracing every pass: the same charts, schedule, denoiser and
/// maps as [`bake_progressive`], whose CPU tracer it replaces.
pub fn bake_progressive_with(
    scene: &BakeScene,
    settings: &BakeSettings,
    progress: &BakeProgress,
    (view, sink): (Option<BakeView>, &mut dyn PassSink),
    tracer: &mut dyn PassTracer,
) -> Option<Vec<Lightmap>> {
    // The view's visibility is a CPU trace, built only when there is a view.
    let rays = view.map(|_| Rays::build(triangles(scene)));
    let run = (view.zip(rays.as_ref()), workers());
    progressive_through(scene, settings, progress, run, (sink, tracer))
}

fn workers() -> usize {
    thread::available_parallelism().map_or(1, |n| n.get())
}

pub(in crate::lightmap) fn progressive_on(
    scene: &BakeScene,
    settings: &BakeSettings,
    progress: &BakeProgress,
    (view, threads): (Option<BakeView>, usize),
    sink: &mut dyn PassSink,
) -> Option<Vec<Lightmap>> {
    let rays = Rays::build(triangles(scene));
    let mut cpu = CpuPasses::new(Tracer::new(scene, &rays), settings, threads);
    let run = (view.map(|v| (v, &rays)), threads);
    progressive_through(scene, settings, progress, run, (sink, &mut cpu))
}

type Viewed<'a> = Option<(BakeView, &'a Rays)>;

fn progressive_through(
    scene: &BakeScene,
    settings: &BakeSettings,
    progress: &BakeProgress,
    (view, threads): (Viewed, usize),
    (sink, tracer): (&mut dyn PassSink, &mut dyn PassTracer),
) -> Option<Vec<Lightmap>> {
    let (heads, points) = receivers(scene, settings);
    if progress.is_cancelled() {
        return None;
    }
    let seen = match view {
        Some((v, rays)) => Some(v.seen(rays, &points, threads, progress)?),
        None => None,
    };
    let split = seen.as_ref().is_some_and(|s| {
        let all = s.iter().flatten();
        all.clone().any(|&b| b) && all.into_iter().any(|&b| !b)
    });
    let steps = steps(settings.samples, settings.samples_per_pass, split);
    announce(scene, settings, progress, (&heads, &points), steps.len());
    let meshes = heads.iter().map(|&(i, _)| i as u64).collect();
    tracer.begin(BakeTexels {
        charts: points,
        meshes,
        seen,
    });
    let run = Run {
        scene,
        settings,
        progress,
        heads: &heads,
        sizes: heads.iter().map(|h| h.1).collect(),
        layouts: heads.iter().map(|_| Mutex::new(None)).collect(),
        orphans: AtomicUsize::new(0),
    };
    run.steps(&steps, tracer, sink)
}

impl Run<'_> {
    fn steps(
        &self,
        steps: &[PassSamples],
        tracer: &mut dyn PassTracer,
        sink: &mut dyn PassSink,
    ) -> Option<Vec<Lightmap>> {
        let none = PassSamples { seen: 0, rest: 0 };
        let mut done = none;
        for (k, &step) in steps.iter().enumerate() {
            let last = k + 1 == steps.len();
            let ask = PassAsk {
                done,
                step,
                last,
                show: false,
            };
            let maps = self.pass(tracer, ask)?;
            done = PassSamples {
                seen: done.seen + step.seen,
                rest: done.rest + step.rest,
            };
            let pass = Pass {
                done: k as u32 + 1,
                passes: steps.len() as u32,
                samples: done.rest.min(done.seen),
                view: done.seen,
                target: self.settings.samples,
            };
            if last {
                self.progress.pass_done(pass);
                note_buried(self.orphans.load(Ordering::Relaxed));
                return Some(maps);
            }
            if sink.wants() {
                let ask = PassAsk {
                    done,
                    step: none,
                    last: false,
                    show: true,
                };
                let maps = self.pass(tracer, ask)?;
                sink.pass(pass, maps);
            }
            // Counted after the sink took the maps, so the editor's card never counts a pass the
            // viewport cannot show yet.
            self.progress.pass_done(pass);
        }
        None
    }
}

fn announce(
    scene: &BakeScene,
    settings: &BakeSettings,
    progress: &BakeProgress,
    (heads, points): (&[(usize, u32)], &[Vec<TexelPoint>]),
    steps: usize,
) {
    let passes = u64::from(settings.passes());
    let texels: u64 = points.iter().map(|p| p.len() as u64).sum();
    progress.set_total(texels * passes, heads.len() as u64);
    progress.set_passes(steps as u64, u64::from(settings.samples));
    let sizes = heads.iter().zip(points);
    progress.set_meshes(sizes.map(|((i, _), p)| (scene.meshes[*i].entity, p.len() as u64)));
}

struct Run<'a> {
    scene: &'a BakeScene,
    settings: &'a BakeSettings,
    progress: &'a BakeProgress,
    heads: &'a [(usize, u32)],
    sizes: Vec<u32>,
    layouts: Vec<Mutex<Option<Layout>>>,
    orphans: AtomicUsize,
}

impl Run<'_> {
    /// The pass's maps in chart order; none when the pass wants no light back.
    fn pass(&self, tracer: &mut dyn PassTracer, ask: PassAsk) -> Option<Vec<Lightmap>> {
        let (heads, progress) = (self.heads, self.progress);
        // A preview takes the filter, not the trained denoiser.
        let cleaner = Cleaner {
            denoiser: self.settings.denoiser,
            radius: self.settings.filter_radius,
            trained: if ask.show { None } else { progress.denoiser() },
            progress,
        };
        let maps: Vec<Mutex<Option<Lightmap>>> = heads.iter().map(|_| Mutex::new(None)).collect();
        let out = |c: usize, points: Vec<TexelPoint>, light: Vec<TexelLight>| {
            let mut slot = lock(&self.layouts[c]);
            let shape = slot.get_or_insert_with(|| layout(self.scene, heads[c], &points));
            let at = (heads[c], &*shape);
            let (map, lost) = lightmap(self.scene, at, points, light, self.settings, cleaner);
            if ask.last {
                *slot = None;
                self.orphans.fetch_add(lost, Ordering::Relaxed);
                progress.mesh_done();
            }
            *lock(&maps[c]) = Some(map);
        };
        tracer.pass(ask, PassProgress::new(progress, &self.sizes), &out)?;
        let maps = maps
            .into_iter()
            .map(|m| m.into_inner().unwrap_or_else(PoisonError::into_inner));
        Some(maps.flatten().collect())
    }
}

fn lock<V>(m: &Mutex<V>) -> std::sync::MutexGuard<'_, V> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}
