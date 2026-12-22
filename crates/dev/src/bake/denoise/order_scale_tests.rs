//! The denoise step alone, timed: a tracer that hands back ready-made noisy light drives the
//! bake's own finishing of its charts, so no path is traced.

use std::sync::Arc;
use std::time::Instant;

use glam::Vec3;

use super::{available, Oidn};
use crate::bake::lightmap::memory_tests::planes;
use rusty_lighting::lightmap::{
    bake_progressive_with, BakeProgress, BakeTexels, ChartLight, Lightmap, Pass, PassAsk,
    PassProgress, PassTracer, TexelLight,
};
use rusty_scene::lighting::settings::BakeSettings;

struct Noise(Option<BakeTexels>);

impl PassTracer for Noise {
    fn begin(&mut self, texels: BakeTexels) {
        self.0 = Some(texels);
    }

    fn pass(&mut self, ask: PassAsk, progress: PassProgress, out: &ChartLight) -> Option<()> {
        let charts = &self.0.as_ref()?.charts;
        if !ask.wants_light() {
            return Some(());
        }
        progress.each_chart(charts.len(), |c| {
            let lit = |k: usize| {
                let grain = (k.wrapping_mul(2_654_435_761) >> 7) as u8;
                TexelLight {
                    indirect: Vec3::splat(f32::from(grain) / 255.0),
                    indirect_dir: Vec3::Y * 0.1,
                    valid: true,
                    ..TexelLight::INSIDE
                }
            };
            out(
                c,
                charts[c].clone(),
                (0..charts[c].len()).map(lit).collect(),
            );
        })
    }
}

/// `small` quads of `edge` texels and one of `large`, at `large_at` in the scene's order.
fn finish(small: usize, edge: u32, large: u32, large_at: usize) -> (f64, f64) {
    let mut scene = planes(small, edge as f32);
    let mut ground = planes(1, large as f32).meshes.remove(0);
    ground.entity = small as u32 + 1;
    scene.meshes.insert(large_at, ground);
    let settings = BakeSettings {
        texels_per_unit: 1.0,
        samples_per_pass: BakeSettings::DEFAULT_SAMPLES,
        ..Default::default()
    };
    let oidn = Arc::new(Oidn::default());
    let progress = BakeProgress::default().with_denoiser(oidn.clone());
    let mut sink = |_: Pass, _: Vec<Lightmap>| {};
    let from = Instant::now();
    let on = (
        None,
        &mut sink as &mut dyn rusty_lighting::lightmap::PassSink,
    );
    let maps = bake_progressive_with(&scene, &settings, &progress, on, &mut Noise(None));
    let wall = from.elapsed().as_secs_f64();
    assert_eq!(maps.expect("not cancelled").len(), small + 1);
    assert_eq!(oidn.spent().0, small as u64 + 1, "every chart denoised");
    (wall, oidn.spent().1.as_secs_f64())
}

#[test]
// lint: allow(skip) a release-build timing of the denoise step, run by hand
#[ignore = "a release-build measurement, run by hand"]
fn denoise_step_cost() {
    available().expect("this measurement needs OIDN");
    println!("| charts | the large one | wall | OIDN, summed |");
    for (name, small, large_at) in [("815", 814, 0), ("815", 814, 814), ("11", 10, 0)] {
        let (wall, busy) = finish(small, 64, 1016, large_at);
        let at = if large_at == 0 { "first" } else { "last" };
        println!("| {name} | {at} | {wall:.1} s | {busy:.1} s |");
    }
}
