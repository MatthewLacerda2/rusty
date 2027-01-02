use glam::Vec3;

use super::build::Leaf;
use super::fixtures::{level_with, rays, Fixture};
use super::top::{MORE, TOP_LEAF};
use super::walk::trace_closest;
use super::Path;
use crate::rig::Rig;

#[test]
fn gpu_both_paths_hit_what_the_cpu_walk_hits() {
    for path in [Path::Shader, Path::Hardware] {
        for (leaf, moving) in [(None, false), (Some(Leaf { max: 8, cost: 1.0 }), true)] {
            TOP_LEAF.set(leaf);
            let several = agrees(path, moving);
            TOP_LEAF.set(None);
            assert_eq!(
                several,
                leaf.is_some(),
                "top leaves of one instance, or several"
            );
        }
    }
}

/// Whether a top leaf held several instances; with `moving`, the cubes in the moving top.
fn agrees(path: Path, moving: bool) -> bool {
    let Some(mut r) = Rig::or_skip() else {
        return TOP_LEAF.get().is_some();
    };
    if !r.trace_through(path) {
        return TOP_LEAF.get().is_some();
    }
    let scene = level_with(moving);
    r.extract_scene(&scene);
    r.take_rays(&scene, moving.then_some(u32::MAX))
        .expect("fits");
    let tree = r.ray_tree(&scene);
    assert_eq!(tree.path(), Some(path));
    assert_eq!(tree.moving_count(), if moving { 9 } else { 0 });
    let packed = r.packed_rays(&scene);
    assert!(packed.instances.len() >= 15, "every solid is traced");
    let mut eyes = Fixture::one(0, glam::Mat4::IDENTITY);
    eyes.eyes = (Vec3::new(-4.0, 0.2, -1.0), Vec3::new(5.0, 3.0, 4.0));
    let rays = rays(&eyes, 2000);
    let gpu = r.trace(&scene, &rays, moving);
    let (mut hits, mut ties) = (0, 0);
    for (&(o, d, reach), &(theirs, any)) in rays.iter().zip(&gpu) {
        let ours = trace_closest(&packed, o, d, reach);
        assert_eq!(any, theirs.is_some(), "trace_any and trace_closest agree");
        hits += usize::from(ours.is_some());
        match (ours, theirs) {
            (Some(a), Some(b)) if (a.slot, a.tri) == (b.slot, b.tri) => {
                assert!((a.t - b.t).abs() <= 1e-4 * a.t.max(1.0), "{a:?} vs {b:?}");
                assert!((a.u - b.u).abs() < 1e-3 && (a.v - b.v).abs() < 1e-3);
            }
            (None, None) => {}
            (a, b) => {
                let edge = |h: super::walk::Hit| h.u < 1e-3 || h.v < 1e-3 || h.u + h.v > 1.0 - 1e-3;
                assert!(
                    a.into_iter().chain(b).all(edge),
                    "{a:?} vs {b:?} off an edge"
                );
                ties += 1;
            }
        }
    }
    assert!(hits > 1000, "most rays hit: {hits}");
    assert!(ties <= 10, "{ties} edge ties of 2000 rays");
    packed.instances.iter().any(|i| i.runs & MORE != 0)
}
