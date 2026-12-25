//! A shadow ray passes what casts none, which a ray that looks for a surface still meets.

use glam::{Mat4, Vec3};

use super::build::Leaf;
use super::fixtures::{rays, Fixture};
use super::probe::trace_tops;
use super::top::TOP_LEAF;
use super::trace_gpu_tests::level_with;
use super::{walk, Path};
use rusty_components::ShadowCasting;

fn agrees(path: Path, moving: bool) {
    let Some(mut r) = crate::test_gpu::headless_or_skip(8, 8) else {
        return;
    };
    if !r.trace_through(path) {
        return;
    }
    let mut eyes = Fixture::one(0, Mat4::IDENTITY);
    eyes.eyes = (Vec3::new(-4.0, 0.2, -1.0), Vec3::new(5.0, 3.0, 4.0));
    let rays = rays(&eyes, 2000);
    let mut scene = level_with(moving);
    r.extract_scene(&scene);
    let all = trace_tops(&mut r, &scene, &rays, moving);
    let odd: Vec<u32> = scene.world.ids_with_mesh().into_iter().step_by(2).collect();
    for &id in &odd {
        scene.world.mesh_mut(id).unwrap().cast_shadows = ShadowCasting::Off;
    }
    r.extract_scene(&scene);
    let some = trace_tops(&mut r, &scene, &rays, moving);
    let packed = r.ray_tree(&scene).expect("extracted").packed();
    for id in odd {
        scene.world.set_mesh(id, None);
    }
    r.extract_scene(&scene);
    let without = trace_tops(&mut r, &scene, &rays, moving);
    let mut passed = 0;
    for (i, &(o, d, reach)) in rays.iter().enumerate() {
        assert_eq!(
            some[i].0.map(|h| h.t),
            all[i].0.map(|h| h.t),
            "{path:?}: still met"
        );
        assert_eq!(some[i].1, without[i].1, "{path:?}: ray {i}");
        assert_eq!(
            some[i].1,
            walk::trace_any(&packed, o, d, reach),
            "the walk's"
        );
        passed += u32::from(some[i].1 != all[i].1);
    }
    assert!(passed > 100, "{passed} pass one");
}

#[test]
fn gpu_a_shadow_ray_passes_what_casts_none_and_stops_at_the_rest() {
    for path in [Path::Shader, Path::Hardware] {
        for (leaf, moving) in [(None, false), (Some(Leaf { max: 8, cost: 1.0 }), true)] {
            TOP_LEAF.set(leaf);
            agrees(path, moving);
            TOP_LEAF.set(None);
        }
    }
}
