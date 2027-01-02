//! The GPU tracer bakes through the pass seam: every texel counted, and the light it hands out
//! is the CPU's finished light of the same texels.

use crate::bake::device::device_or_skip;
use std::sync::Mutex;

use super::compare::{gap, indirect_gap};
use super::cornell::{cornell, settings, ALL};
use super::{GpuTracer, DIRECT_TOLERANCE, INDIRECT_TOLERANCE};
use rusty_lighting::lightmap::{
    bake_progressive_with, traced_texels, BakeProgress, BakeTexels, ChartLight, Lightmap, Pass,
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
fn gpu_a_progressive_bake_through_the_gpu_tracer_hands_out_the_cpus_light() {
    let Some(r) = device_or_skip() else {
        return;
    };
    let s = cornell(ALL);
    let settings = rusty_scene::lighting::settings::BakeSettings {
        texels_per_unit: 2.0,
        max_lightmap_size: 16,
        samples_per_pass: 2,
        ..settings(5, 6, 3)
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
        let want = traced_texels(&s, &settings, &texels);
        let (g, i) = (gap(&want, &light), indirect_gap(&want, &light));
        eprintln!(
            "chart {c}: GPU against CPU: direct mean {:.2e}, worst {:.2e}; indirect mean {:.2e}, worst {:.2e}",
            g.mean, g.worst, i.mean, i.worst
        );
        assert!(
            g.mean <= DIRECT_TOLERANCE.0 && g.worst <= DIRECT_TOLERANCE.1,
            "chart {c}: {g:?}"
        );
        assert!(
            i.mean <= INDIRECT_TOLERANCE.0 && i.worst <= INDIRECT_TOLERANCE.1,
            "chart {c}: {i:?}"
        );
        let valid = |l: &[TexelLight]| l.iter().map(|t| t.valid).collect::<Vec<_>>();
        assert_eq!(valid(&want), valid(&light), "chart {c}");
    }
}
