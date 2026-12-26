//! The kept rows are drawn nearest bucket first, and a kept order carries nothing into the next.

use glam::Vec3;

use super::tests::solids;
use crate::draw::batch::sort::{depth_bucket, view_depth};
use crate::scene::fixture::{eye, yard};
use rusty_scene::{Camera, Scene};

/// One batch of boxes, at `depths` down the view.
fn boxes(depths: &[f32]) -> (Scene, Vec<u32>) {
    let cam = eye();
    let mut scene = yard(0);
    let ids = depths.iter().map(|&depth| {
        let kind = Some(rusty_scene::create::Primitive::Box);
        let id = rusty_scene::create::create_entity(&mut scene, "Box", kind);
        let at = cam.position + cam.forward() * depth + Vec3::X * 0.01;
        scene.world.transform_mut(id).unwrap().position = at;
        scene.world.set_static(id, true);
        id
    });
    let ids = ids.collect();
    (scene, ids)
}

#[test]
fn gpu_the_kept_rows_go_nearest_bucket_first_then_in_row_order() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(32, 32) else {
        return;
    };
    // The third shares the first's bucket, and the last is nearest of all.
    let depths = [20.0, 40.0, 20.5, 5.0];
    let cam = eye();
    let bucket = |d: f32| depth_bucket(view_depth(cam.forward() * d, Vec3::ZERO, cam.forward()));
    assert_eq!(bucket(20.0), bucket(20.5));
    let (scene, ids) = boxes(&depths);
    let mut drawn = |cam: &Camera| {
        r.extract_scene(&scene);
        let solids = solids(&mut r, &scene, cam);
        let rs = r.retained.scene(scene.id()).expect("extracted");
        let batch = solids.draws.batches().next().expect("a batch of boxes");
        let run = batch.instances.start as usize..batch.instances.end as usize;
        let by_slot = |slot| {
            ids.iter()
                .position(|&id| rs.object(id).unwrap().slot == slot)
        };
        let run = solids.draws.instances[run].iter();
        run.map(|i| by_slot(i.object).unwrap()).collect::<Vec<_>>()
    };
    assert_eq!(drawn(&cam), [3, 0, 2, 1]);
    // Fewer visible than the frame before, the rows as they were.
    let mut near = cam.clone();
    near.far = 30.0;
    assert_eq!(drawn(&near), [3, 0, 2]);
}
