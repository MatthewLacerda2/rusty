//! Light probes, traced on the CPU whatever `BakeSettings::lightmapper` says: the bounced, sky
//! and emitted light over the whole sphere, plus the `Baked` lights' direct light ([`direct`]).

mod direct;
#[cfg(test)]
mod edge_tests;
mod levels;
#[cfg(test)]
mod tests;

pub use direct::{baked_direct_sh, mixed_occlusion};
pub(super) use levels::coarser_levels;

use glam::{Vec3, Vec4};

use super::bake::{pool, triangles};
use super::input::BakeScene;
use super::progress::BakeProgress;
use super::rays::Rays;
use super::rng::Rng;
use super::trace::Tracer;
use direct::direct_sh;
use rusty_scene::lighting::settings::BakeSettings;
use rusty_scene::lighting::sh::Sh9;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProbeLight {
    pub sh: Sh9,
    /// Per shadowmask channel, how much of its `Mixed` light arrives: 1 lit.
    pub occlusion: Vec4,
}

/// A pure function of its arguments, on any thread count. `progress` counts probes, and a
/// cancel, which gives `None`, is noticed between two of them.
pub fn bake_probes(
    scene: &BakeScene,
    settings: &BakeSettings,
    positions: &[Vec3],
    progress: &BakeProgress,
) -> Option<Vec<ProbeLight>> {
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    bake_probes_on(scene, settings, positions, progress, threads)
}

fn bake_probes_on(
    scene: &BakeScene,
    settings: &BakeSettings,
    positions: &[Vec3],
    progress: &BakeProgress,
    threads: usize,
) -> Option<Vec<ProbeLight>> {
    progress.set_total(positions.len() as u64, 0);
    if positions.is_empty() {
        return Some(Vec::new());
    }
    let rays = Rays::build(triangles(scene));
    let tracer = Tracer::new(scene, &rays);
    let paths = (settings.probe_sample_count(), settings.bounces);
    let light = |i: usize, p: Vec3| {
        let mut rng = Rng::light_probe(settings.seed, i as u64);
        let mut sh = tracer.probe(p, paths, &mut rng);
        sh.accumulate(&direct_sh(scene, &rays, p));
        let occlusion = tracer.mask(p);
        ProbeLight { sh, occlusion }
    };
    // One probe a batch: it is thousands of rays, where a texel is a few.
    let batches = positions.iter().map(|&p| vec![p]).collect();
    let trace = |_: usize, i: usize, batch: &mut [Vec3]| {
        let lit: Vec<ProbeLight> = batch.iter().map(|&p| light(i, p)).collect();
        (lit, batch.len() as u64)
    };
    let all = |_: usize, _: Vec<Vec<Vec3>>, lit: Vec<ProbeLight>| lit;
    let charts = pool::run_batched(
        (vec![batches], &[0]),
        threads,
        progress,
        &|_, _| false,
        trace,
        all,
    )?;
    Some(charts.into_iter().flatten().collect())
}
