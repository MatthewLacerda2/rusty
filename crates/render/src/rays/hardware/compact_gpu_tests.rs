use glam::Vec3;

use super::super::gpu_tests::{eyes, renderer};
use super::super::FAIL;
use super::{Stage, COPIES};
use crate::rays::probe::trace_tops;
use crate::rays::walk::{trace_closest, Hit};
use crate::Renderer;
use rusty_scene::create::{create_entity, Primitive};
use rusty_scene::Scene;

/// A traced frame, its work done before the next; how many meshes are (built, asked, copied,
/// spent, done) after it.
pub(super) fn frame(r: &mut Renderer, scene: &Scene) -> [usize; 5] {
    r.extract_scene(scene);
    r.take_rays(scene, Some(u32::MAX)).expect("fits");
    r.release_rays();
    let done = r.device.poll(wgpu::PollType::wait_indefinitely());
    done.expect("the GPU finishes");
    let tree = &r.retained.scene(scene.id()).expect("extracted").rays;
    let held = &tree.gpu.as_ref().expect("uploaded").hardware;
    let mut stages = [0; 5];
    for mesh in held.as_ref().expect("in hardware").blases.values() {
        let at = match mesh.stage {
            Stage::Built => 0,
            Stage::Asked => 1,
            Stage::Copied(_) => 2,
            Stage::Spent(_) => 3,
            Stage::Done => 4,
        };
        stages[at] += 1;
    }
    stages
}

/// The bytes of the meshes' structures, by whether they are the compacted ones.
pub(super) fn structures(r: &Renderer) -> [u64; 2] {
    let report = r
        .device
        .generate_allocator_report()
        .expect("Vulkan reports");
    let all = report.allocations.iter();
    let meshes = all.filter(|a| a.name.starts_with("Ray Mesh"));
    meshes.fold([0, 0], |mut sum, a| {
        sum[usize::from(a.name.contains("compacted"))] += a.size;
        sum
    })
}

/// `n` cubes, no two of one mesh, in a grid.
pub(super) fn many(n: usize) -> Scene {
    let mut scene = Scene::new();
    scene.skybox_path = String::new();
    for i in 0..n {
        let id = create_entity(&mut scene, "Own", Some(Primitive::Box));
        edit(&mut scene, id, 1.0 + i as f32 * 0.01);
        let at = Vec3::new((i % 5) as f32 - 2.0, 1.0, (i / 5) as f32 - 1.0) * 1.6;
        scene.world.transform_mut(id).unwrap().position = at;
        scene.world.set_static(id, i % 2 == 0);
    }
    scene
}

pub(super) fn edit(scene: &mut Scene, id: u32, taller: f32) {
    let mut mesh = scene.world.mesh_mut(id).expect("a mesh");
    let vertices = mesh.vertices_mut().iter_mut();
    vertices.for_each(|v| v.position[1] *= taller);
}

/// The structures as they stand meet what the CPU's walk does.
pub(super) fn agree(r: &mut Renderer, scene: &Scene, when: &str) {
    let rays = eyes(400);
    let tree = &mut r.retained.scene_mut(scene.id()).expect("extracted").rays;
    tree.held = true; // no step before the trace
    let packed = r.packed_rays(scene).expect("extracted");
    let walk = |&(o, d, reach): &_| trace_closest(&packed, o, d, reach);
    let walked: Vec<_> = rays.iter().map(walk).collect();
    let asked = trace_tops(r, scene, &rays, true);
    assert!(walked.iter().flatten().count() > 20);
    let same = |w: Hit, a: Hit| w.slot == a.slot && (w.t - a.t).abs() < 1e-3;
    let pairs = walked.into_iter().zip(asked.into_iter().map(|a| a.0));
    let differ = pairs.filter(|&(w, a)| match w.zip(a) {
        Some((w, a)) => !same(w, a),
        None => w.is_some() != a.is_some(),
    });
    // Lavapipe: 0. A ray down a triangle's edge may go either way.
    assert!(differ.count() <= 2, "{when}");
}

#[test]
fn gpu_a_round_copies_a_few_a_frame_then_the_same_hits_come_from_smaller_structures() {
    let Some(mut r) = renderer() else {
        return;
    };
    let n = 2 * COPIES + 1;
    let scene = many(n);
    assert_eq!(
        frame(&mut r, &scene),
        [0, n, 0, 0, 0],
        "their sizes asked for"
    );
    let [first, none] = structures(&r);
    assert!(first > 0 && none == 0);
    agree(&mut r, &scene, "before");
    for copied in [COPIES, 2 * COPIES, n] {
        assert_eq!(frame(&mut r, &scene), [0, n - copied, copied, 0, 0]);
        agree(&mut r, &scene, "traced in the first structures meanwhile");
    }
    r.frame_counters = Default::default();
    assert_eq!(frame(&mut r, &scene), [0, 0, 0, n, 0], "all at once");
    assert_eq!(
        r.frame_counters.ray_tree_rebuilds, 0,
        "the scene is as it was"
    );
    agree(&mut r, &scene, "after");
    for freed in [COPIES, 2 * COPIES, n] {
        assert_eq!(frame(&mut r, &scene), [0, 0, 0, n - freed, freed]);
    }
    r.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let [left, small] = structures(&r);
    assert_eq!(left, 0, "the first ones are freed");
    assert!(small > 0 && small <= first, "{small} of {first} bytes");
    assert_eq!(frame(&mut r, &scene), [0, 0, 0, 0, n], "and no more steps");
}

#[test]
fn gpu_a_copy_that_fails_leaves_the_mesh_its_first_structure() {
    let Some(mut r) = renderer() else {
        return;
    };
    let scene = many(COPIES);
    frame(&mut r, &scene);
    FAIL.set(true);
    assert_eq!(
        frame(&mut r, &scene),
        [0, 0, 0, 0, COPIES],
        "given up, not asked again"
    );
    FAIL.set(false);
    agree(&mut r, &scene, "still in hardware");
}
