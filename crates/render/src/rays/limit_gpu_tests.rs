use glam::Vec3;

use super::fixtures::{rays, Fixture};
use super::gpu::{LIMIT, TRI_ROOM};
use super::probe::trace;
use super::trace_gpu_tests::{level, on_each_path};
use crate::Renderer;
use rusty_scene::create::{create_entity, Primitive};
use rusty_scene::Scene;

fn refusals(r: &mut Renderer, scene: &Scene) -> usize {
    r.extract_scene(scene);
    r.ray_tree(scene).expect("extracted");
    let logged = rusty_test_support::logs::take();
    logged
        .iter()
        .filter(|m| m.contains("ray-traced tree"))
        .count()
}

#[test]
fn gpu_a_tree_past_the_device_limit_is_refused_whole_and_said_once() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(8, 8) else {
        return;
    };
    let mut scene = level();
    let ids = scene.world.ids_with_mesh();
    rusty_test_support::logs::init();
    rusty_test_support::logs::take(); // what earlier code on this thread logged
    LIMIT.set(Some(1024));
    assert_eq!(refusals(&mut r, &scene), 1, "a refusal is said");
    let tree = r.ray_tree(&scene).expect("extracted");
    assert_eq!(tree.gpu_bytes(), 0, "a refused tree holds no bytes");
    assert_eq!(r.ray_traced_objects(), 0, "nor anything to hit");
    let packed = r.packed_rays(&scene).expect("extracted");
    assert_eq!(packed.tris.len(), 14, "what it traces: a plane and a box");
    let mut eyes = Fixture::one(0, glam::Mat4::IDENTITY);
    eyes.eyes = (Vec3::new(-4.0, 0.2, -1.0), Vec3::new(5.0, 3.0, 4.0));
    let rays = rays(&eyes, 200);
    let hits = trace(&mut r, &scene, &rays);
    assert!(
        hits.iter().all(|&(hit, any)| hit.is_none() && !any),
        "every ray misses"
    );
    scene.world.transform_mut(ids[3]).unwrap().position += Vec3::Y;
    assert_eq!(
        refusals(&mut r, &scene),
        0,
        "said once, not on every rebuild"
    );
    LIMIT.set(None);
    scene.world.transform_mut(ids[3]).unwrap().position -= Vec3::Y;
    assert_eq!(refusals(&mut r, &scene), 0);
    let tree = r.ray_tree(&scene).expect("extracted");
    assert!(
        tree.gpu_bytes() > 1024,
        "under the device's own limit it fits again"
    );
    let hits = trace(&mut r, &scene, &rays);
    assert!(hits.iter().any(|(hit, _)| hit.is_some()), "and rays hit it");
}

/// A frame with the movers' top: whether it was taken, the mesh trees built, the refusals said.
fn frame(r: &mut Renderer, scene: &Scene) -> (bool, u32, usize) {
    r.frame_counters = Default::default();
    r.extract_scene(scene);
    let taken = r.take_rays(scene, Some(u32::MAX)).is_some();
    r.release_rays();
    let logged = rusty_test_support::logs::take();
    let said = logged.iter().filter(|m| m.contains("is not uploaded"));
    (taken, r.frame_counters.ray_mesh_builds, said.count())
}

#[test]
fn gpu_movers_leaving_a_refused_tree_build_nothing_until_it_fits() {
    rusty_test_support::logs::init();
    on_each_path(|r| {
        TRI_ROOM.set(Some(0));
        // A ball's triangles pass it, the rest does not.
        LIMIT.set(Some(16 << 10));
        for statics_fit in [true, false] {
            let mut scene = level();
            let mut ball = |fixed| {
                let id = create_entity(&mut scene, "Ball", Some(Primitive::Sphere));
                scene.world.set_static(id, fixed);
                id
            };
            let balls = [(); 3].map(|()| ball(false));
            if !statics_fit {
                ball(true);
            }
            rusty_test_support::logs::take();
            assert_eq!(frame(r, &scene), (false, 3, 1), "{statics_fit}");
            for id in &balls[..2] {
                scene.world.despawn(*id);
                assert_eq!(frame(r, &scene), (false, 0, 0), "{statics_fit}: one fewer");
            }
            scene.world.despawn(balls[2]);
            let last = if statics_fit {
                (true, 2, 0)
            } else {
                (false, 0, 0)
            };
            assert_eq!(frame(r, &scene), last, "{statics_fit}: none left");
        }
        LIMIT.set(None);
        TRI_ROOM.set(None);
    });
}
