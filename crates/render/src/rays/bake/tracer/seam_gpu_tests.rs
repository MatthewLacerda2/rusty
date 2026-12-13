//! The GPU tracer bakes through the pass seam: every texel counted, and the light it hands out
//! is the CPU's direct half of the same texels.

use std::sync::Mutex;

use super::compare::gap;
use super::scenes::{scene, settings, shapes};
use super::{GpuTracer, DIRECT_TOLERANCE};
use rusty_lighting::lightmap::{
    bake_progressive_with, direct_texels, BakeProgress, BakeTexels, ChartLight, Lightmap, Pass,
    PassAsk, PassProgress, PassTracer, TexelLight, TexelPoint,
};

type Charts = Vec<(usize, Vec<TexelPoint>, Vec<TexelLight>)>;

/// The GPU tracer, keeping what the last pass handed out.
struct Kept {
    gpu: GpuTracer,
    meshes: Vec<u64>,
    last: Mutex<Charts>,
}

impl PassTracer for Kept {
    fn begin(&mut self, texels: BakeTexels) {
        self.meshes = texels.meshes.clone();
        self.gpu.begin(texels);
    }

    fn pass(&mut self, ask: PassAsk, progress: PassProgress, out: &ChartLight) -> Option<()> {
        let last = &self.last;
        let keep = |c: usize, points: Vec<TexelPoint>, light: Vec<TexelLight>| {
            if ask.last {
                let mut held = last.lock().expect("one pass at a time");
                held.push((c, points.clone(), light.clone()));
            }
            out(c, points, light);
        };
        self.gpu.pass(ask, progress, &keep)
    }
}

#[test]
fn gpu_a_progressive_bake_through_the_gpu_tracer_hands_out_the_cpus_direct_light() {
    let Some(r) = crate::test_gpu::headless_or_skip(8, 8) else {
        return;
    };
    let s = scene(shapes()[2].1);
    let settings = rusty_scene::lighting::settings::BakeSettings {
        texels_per_unit: 2.0,
        max_lightmap_size: 16,
        samples: 6,
        samples_per_pass: 2,
        ..settings(5)
    };
    let gpu = GpuTracer::new((&r.device, &r.queue), &s, &settings).expect("fits");
    let mut kept = Kept {
        gpu,
        meshes: Vec::new(),
        last: Mutex::new(Vec::new()),
    };
    let progress = BakeProgress::default();
    let mut sink = |_: Pass, _: Vec<Lightmap>| {};
    let maps = bake_progressive_with(&s, &settings, &progress, (None, &mut sink), &mut kept);
    assert!(!maps.expect("not cancelled").is_empty());
    assert!(kept.gpu.failure().is_none());
    assert_eq!(
        progress.done(),
        progress.total(),
        "every texel of every pass"
    );
    let charts = kept.last.into_inner().expect("held");
    assert!(!charts.is_empty());
    for (c, points, light) in charts {
        let texels: Vec<_> = points.iter().map(|&p| (kept.meshes[c], p)).collect();
        let want = direct_texels(&s, &settings, &texels);
        let g = gap(&want, &light);
        eprintln!(
            "chart {c}: GPU against CPU: mean {:.2e}, worst {:.2e}",
            g.mean, g.worst
        );
        assert!(
            g.mean <= DIRECT_TOLERANCE.0 && g.worst <= DIRECT_TOLERANCE.1,
            "chart {c}: {g:?}"
        );
        let valid = |l: &[TexelLight]| l.iter().map(|t| t.valid).collect::<Vec<_>>();
        assert_eq!(valid(&want), valid(&light), "chart {c}");
        assert!(
            light.iter().all(|t| t.indirect == glam::Vec3::ZERO),
            "no indirect light yet"
        );
    }
}
