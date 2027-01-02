//! The GPU tracer's charts are finished (assembled, denoised) as the CPU's are: on several
//! cores, a cancel noticed between two of them.

use crate::bake::device::device_or_skip;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::Duration;

use super::cornell::{cornell, settings, ALL};
use super::GpuTracer;
use rusty_lighting::lightmap::{
    bake_progressive_with, BakeProgress, BakeTexels, ChartLight, Lightmap, Pass, PassAsk,
    PassProgress, PassTracer, TexelLight, TexelPoint,
};

/// The GPU tracer, `seen` called with each chart of the last pass before the bake takes it.
struct Watched<'a> {
    gpu: GpuTracer,
    seen: &'a (dyn Fn() + Sync),
}

impl PassTracer for Watched<'_> {
    fn begin(&mut self, texels: BakeTexels) {
        self.gpu.begin(texels);
    }

    fn pass(&mut self, ask: PassAsk, progress: PassProgress, out: &ChartLight) -> Option<()> {
        let watched = |c: usize, points: Vec<TexelPoint>, light: Vec<TexelLight>| {
            if ask.last {
                (self.seen)();
            }
            out(c, points, light);
        };
        self.gpu.pass(ask, progress, &watched)
    }
}

/// A bake of 24 boxes, over a hundred charts; `None` without an adapter.
fn bake(progress: &BakeProgress, seen: &(dyn Fn() + Sync)) -> Option<Option<Vec<Lightmap>>> {
    let r = device_or_skip()?;
    let mut scene = cornell(ALL);
    let one = scene.meshes.clone();
    for _ in 1..24 {
        scene.meshes.extend(one.iter().cloned());
    }
    let settings = rusty_scene::lighting::settings::BakeSettings {
        texels_per_unit: 1.0,
        max_lightmap_size: 8,
        ..settings(1, 1, 3)
    };
    let gpu = GpuTracer::new((&r.device, &r.queue), &scene, &settings).expect("fits");
    let mut watched = Watched { gpu, seen };
    let mut sink = |_: Pass, _: Vec<Lightmap>| {};
    let on = (
        None,
        &mut sink as &mut dyn rusty_lighting::lightmap::PassSink,
    );
    Some(bake_progressive_with(
        &scene,
        &settings,
        progress,
        on,
        &mut watched,
    ))
}

fn cores() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get())
}

#[test]
fn gpu_two_charts_of_a_gpu_bake_are_finished_at_once() {
    if cores() < 2 {
        return;
    }
    let (begun, second) = (Mutex::new(0), Condvar::new());
    let alone = AtomicUsize::new(0);
    // The first chart waits for the second to begin.
    let seen = || {
        let mut n = begun.lock().expect("no panic holds it");
        *n += 1;
        second.notify_all();
        if *n == 1 {
            let wait = second.wait_timeout_while(n, Duration::from_secs(20), |n| *n < 2);
            let late = wait.expect("no panic holds it").1.timed_out();
            alone.fetch_add(usize::from(late), Ordering::Relaxed);
        }
    };
    let Some(maps) = bake(&BakeProgress::default(), &seen) else {
        return;
    };
    assert_eq!(alone.into_inner(), 0, "one chart held every other back");
    let maps = maps.expect("not cancelled");
    assert_eq!(maps.len(), begun.into_inner().expect("no panic held it"));
    assert!(maps.len() > 100, "{}", maps.len());
}

#[test]
fn gpu_a_cancel_while_a_gpu_bakes_charts_are_finished_leaves_the_rest() {
    let progress = BakeProgress::default();
    let finished = AtomicUsize::new(0);
    let seen = || {
        finished.fetch_add(1, Ordering::Relaxed);
        progress.cancel();
    };
    let Some(maps) = bake(&progress, &seen) else {
        return;
    };
    assert!(maps.is_none(), "cancelled");
    let finished = finished.into_inner();
    assert!((1..=cores()).contains(&finished), "{finished} charts");
}
