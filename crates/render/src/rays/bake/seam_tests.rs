//! A tracer outside `rusty-lighting`, as stage 2's GPU tracer is, moves the bake's progress through
//! the seam's public surface alone: every texel counted, every batch timed.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use glam::{Vec2, Vec3};
use rusty_lighting::lightmap::{
    bake_progressive_with, BakeMesh, BakeObserver, BakeProgress, BakeRun, BakeScene, BakeTexels,
    ChartLight, Lightmap, Pass, PassAsk, PassProgress, PassTracer, TexelLight, TexelPoint,
};
use rusty_scene::lighting::settings::BakeSettings;

#[derive(Default)]
struct Outside(Vec<Vec<TexelPoint>>);

impl PassTracer for Outside {
    fn begin(&mut self, texels: BakeTexels) {
        self.0 = texels.charts;
    }

    fn pass(&mut self, ask: PassAsk, progress: PassProgress, out: &ChartLight) -> Option<()> {
        for (c, points) in self.0.iter().enumerate() {
            if progress.is_cancelled() {
                return None;
            }
            if ask.step.of(false) > 0 {
                progress.batch_started(c);
                progress.advance(points.len() as u64);
                progress.batch_finished(c, points.len());
            }
            if ask.wants_light() {
                let lit = TexelLight {
                    direct: Vec3::splat(0.5),
                    valid: true,
                    ..TexelLight::INSIDE
                };
                out(c, points.clone(), vec![lit; points.len()]);
            }
        }
        Some(())
    }
}

#[derive(Default)]
struct Timed {
    started: AtomicU64,
    texels: AtomicU64,
}

impl BakeObserver for Timed {
    fn meshes(&self, _: &[(u32, u64)]) {}
    fn batch_started(&self, _: usize) {
        self.started.fetch_add(1, Ordering::Relaxed);
    }
    fn batch_finished(&self, _: usize, texels: usize) {
        self.texels.fetch_add(texels as u64, Ordering::Relaxed);
    }
}

/// Two unit-UV floors, so the bake has two charts of texels.
fn floors() -> BakeScene {
    let floor = |entity: u32, y: f32| BakeMesh {
        entity,
        positions: [(-2.0, 2.0), (2.0, 2.0), (2.0, -2.0), (-2.0, -2.0)]
            .map(|(x, z)| Vec3::new(x, y, z))
            .to_vec(),
        normals: vec![Vec3::Y; 4],
        lightmap_uvs: vec![Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y],
        indices: vec![0, 1, 2, 0, 2, 3],
        runs: vec![BakeRun {
            end: 6,
            albedo: Vec3::splat(0.5),
            emissive: Vec3::ZERO,
            occludes: true,
            two_sided: false,
            ..Default::default()
        }],
        ..Default::default()
    };
    BakeScene {
        meshes: vec![floor(1, 0.0), floor(2, 1.0)],
        ..Default::default()
    }
}

#[test]
fn an_outside_tracer_moves_the_bake_progress() {
    let s = BakeSettings {
        texels_per_unit: 2.0,
        max_lightmap_size: 16,
        samples: 6,
        samples_per_pass: 2,
        ..Default::default()
    };
    let timed = Arc::new(Timed::default());
    let progress = BakeProgress::observed(timed.clone());
    let mut sink = |_: Pass, _: Vec<Lightmap>| {};
    let scene = floors();
    let mut tracer = Outside::default();
    let maps = bake_progressive_with(&scene, &s, &progress, (None, &mut sink), &mut tracer);
    assert!(!maps.expect("not cancelled").is_empty());
    assert!(progress.total() > 0);
    assert_eq!(
        progress.done(),
        progress.total(),
        "every texel of every pass"
    );
    let charts = tracer.0.len() as u64;
    assert_eq!(
        timed.started.load(Ordering::Relaxed),
        charts * 3,
        "a batch a chart a pass"
    );
    assert_eq!(timed.texels.load(Ordering::Relaxed), progress.done());
}
