use glam::{Mat4, Vec3};

use super::fixtures::{rays, Fixture};
use super::probe::trace_tops;
use super::walk::trace_closest;
use super::Path;
use crate::stats::RenderSwitch;
use crate::Renderer;
use rusty_scene::Scene;

impl Renderer {
    /// `false` where this adapter has no ray queries to trace through.
    pub(crate) fn trace_through(&mut self, path: Path) -> bool {
        let on = path == Path::Hardware;
        self.switches.set(RenderSwitch::HardwareRays, on);
        let taken = self.ray_path() == path;
        if !taken {
            eprintln!("[rays] skipped: this adapter has no ray queries");
        }
        taken
    }
}

/// `test` with a renderer for each path the adapter has.
pub(super) fn on_each_path(test: impl Fn(&mut Renderer)) {
    for path in [Path::Shader, Path::Hardware] {
        let Some(mut r) = crate::test_gpu::headless_or_skip(8, 8) else {
            return;
        };
        if r.trace_through(path) {
            test(&mut r);
        }
    }
}

/// A frame of SSR with the moving top: what the GPU hits equals what a fresh packing does; returns
/// (static top rebuilds, moving top rebuilds, moving objects).
pub(super) fn step(r: &mut Renderer, scene: &Scene) -> (u32, u32, usize) {
    r.frame_counters = Default::default();
    r.extract_scene(scene);
    r.take_rays(scene, Some(u32::MAX)).expect("fits");
    r.release_rays();
    let tree = &r.retained.scene(scene.id()).expect("extracted").rays;
    let count = tree.moving_count();
    let packed = r.packed_rays(scene).expect("extracted");
    let c = r.frame_counters;
    let mut eyes = Fixture::one(0, Mat4::IDENTITY);
    eyes.eyes = (Vec3::new(-4.0, 0.2, -1.0), Vec3::new(7.0, 3.0, 7.0));
    let rays = rays(&eyes, 400);
    for (&(o, d, reach), (got, _)) in rays.iter().zip(trace_tops(r, scene, &rays, true)) {
        let want = trace_closest(&packed, o, d, reach);
        let [want, got] = [want, got].map(|h| h.map(|h| (h.slot, h.t)));
        let near = |(a, b): ((u32, f32), (u32, f32))| a.0 == b.0 && (a.1 - b.1).abs() < 1e-4;
        let same = want.zip(got).map_or(want.is_none() && got.is_none(), near);
        assert!(same, "the GPU's tree hits {got:?}, a fresh one {want:?}");
    }
    (c.ray_tree_rebuilds, c.ray_moving_rebuilds, count)
}
