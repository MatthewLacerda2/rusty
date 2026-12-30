use glam::{Quat, Vec3};

use super::gpu_tests::{add, eyes, faces, renderer, Rays};
use super::Path;
use crate::rays::fixtures::trs;
use crate::rays::probe::trace_tops;
use crate::rays::walk::{trace_closest, Hit};
use crate::Renderer;
use rusty_components::{MaterialComponent, RenderFace};
use rusty_scene::create::Primitive;
use rusty_scene::Scene;

/// The hardware's structures, edited in place, meet the triangle the CPU's walk does.
fn hits(r: &mut Renderer, scene: &Scene, rays: &Rays, when: &str) -> Vec<Option<Hit>> {
    r.extract_scene(scene);
    let asked = trace_tops(r, scene, rays, true);
    let tree = r.ray_tree(scene).expect("extracted");
    assert_eq!(tree.path(), Some(Path::Hardware));
    let packed = r.packed_rays(scene).expect("extracted");
    let edge = |h: Hit| h.u < 1e-3 || h.v < 1e-3 || h.u + h.v > 1.0 - 1e-3;
    let near = |a: f32, b: f32| (a - b).abs() < 1e-3;
    let mut ties = 0;
    for (ray, &(asked, any)) in rays.iter().zip(&asked) {
        let walked = trace_closest(&packed, ray.0, ray.1, ray.2);
        let same = match (walked, asked) {
            // Two objects may share a plane.
            (Some(w), Some(a)) if w.slot != a.slot => near(w.t, a.t),
            (Some(w), Some(a)) => {
                w.tri == a.tri && near(w.t, a.t) && near(w.u, a.u) && near(w.v, a.v)
            }
            (w, a) => w.is_none() && a.is_none(),
        };
        if !same {
            let on_edge = walked.into_iter().chain(asked).all(edge);
            assert!(on_edge, "{when}: {ray:?} {walked:?} vs {asked:?}");
            ties += 1;
        }
        assert_eq!(any, asked.is_some(), "{when}: a shadow ray, {ray:?}");
    }
    // Lavapipe: 0. A ray down a triangle's edge may go either way.
    assert!(ties <= rays.len() / 200, "{when}: {ties} ties");
    asked.into_iter().map(|a| a.0).collect()
}

/// How many structures the scene's one mesh has.
fn ways(r: &Renderer, scene: &Scene) -> usize {
    let tree = &r.retained.scene(scene.id()).expect("extracted").rays;
    let held = &tree.gpu.as_ref().expect("uploaded").hardware;
    held.as_ref().expect("in hardware").blases.len()
}

/// How far a ray up from inside the box at the origin goes, then one down from above it.
fn reach(r: &mut Renderer, scene: &Scene, when: &str) -> [Option<f32>; 2] {
    let [inside, above] = [Vec3::new(0.2, 0.0, 0.1), Vec3::new(0.2, 5.0, 0.1)];
    let rays = vec![(inside, Vec3::Y, 10.0), (above, Vec3::NEG_Y, 10.0)];
    let met = hits(r, scene, &rays, when);
    [0, 1].map(|i| met[i].map(|h| (h.t * 10.0).round() / 10.0))
}

const FRONT: [Option<f32>; 2] = [None, Some(4.5)];
const BACK: [Option<f32>; 2] = [Some(0.5), Some(5.5)];
const BOTH: [Option<f32>; 2] = [Some(0.5), Some(4.5)];

fn a_box(scene: &mut Scene, at: Vec3, worn: &str, still: bool) -> u32 {
    let world = trs(Vec3::ONE, Quat::IDENTITY, at);
    add(scene, Primitive::Box, world, worn, still)
}

fn one_box(still: bool) -> (Scene, u32) {
    let mut scene = faces();
    let ids = scene.world.ids_with_mesh();
    scene.world.despawn_all(&ids.into_iter().collect());
    let id = a_box(&mut scene, Vec3::ZERO, "front", still);
    (scene, id)
}

#[test]
fn gpu_every_cull_mode_mirrored_or_moving_meets_the_triangle_the_walk_does() {
    let Some(mut r) = renderer() else {
        return;
    };
    let met = hits(&mut r, &faces(), &eyes(4000), "every mode");
    let met = met.iter().flatten().count();
    assert!(met > 1000 && met < 3900, "hits and misses: {met}");
}

#[test]
fn gpu_a_material_s_cull_mode_changed_in_play_is_met_the_next_frame() {
    let Some(mut r) = renderer() else {
        return;
    };
    use RenderFace::{Back, Both, Front};
    for still in [true, false] {
        let (mut scene, _) = one_box(still);
        for (face, met) in [(Front, FRONT), (Both, BOTH), (Back, BACK), (Front, FRONT)] {
            let mut worn = scene.materials["front"].clone();
            worn.render_face = face;
            scene.materials.insert("front".into(), worn);
            let when = format!("still {still}: {face:?}");
            assert_eq!(reach(&mut r, &scene, &when), met, "{when}");
            assert_eq!(ways(&r, &scene), 1, "{when}: the last one is let go");
        }
    }
}

#[test]
fn gpu_a_mesh_worn_one_sided_and_two_sided_is_met_as_each_wears_it() {
    let Some(mut r) = renderer() else {
        return;
    };
    for still in [true, false] {
        let (mut scene, _) = one_box(true);
        let other = a_box(&mut scene, Vec3::X * 3.0, "both", still);
        let inside = [Vec3::ZERO, Vec3::X * 3.0].map(|at| (at + 0.1, Vec3::Y, 10.0));
        let met = hits(&mut r, &scene, &inside.to_vec(), "inside each");
        assert_eq!([met[0].is_some(), met[1].is_some()], [false, true]);
        assert_eq!(ways(&r, &scene), 2);
        let back = MaterialComponent::new("back");
        scene.world.set_material(other, Some(back));
        // Until each way is compacted, and placed so.
        for _ in 0..8 {
            hits(&mut r, &scene, &eyes(500), "changed");
            assert_eq!(ways(&r, &scene), 2, "the way no one wears is let go");
        }
    }
}

#[test]
fn gpu_a_run_whose_slot_changes_is_met_from_its_new_side() {
    let Some(mut r) = renderer() else {
        return;
    };
    for still in [true, false] {
        let (mut scene, id) = one_box(still);
        let mut mesh = scene.world.mesh_mut(id).expect("a box");
        let upper = |&i: &u32| mesh.vertices[i as usize].position[1] > 0.0;
        let top = (mesh.indices.chunks_exact(3)).position(|t| t.iter().all(upper));
        let (first, end) = (top.expect("its top") as u32 * 3, mesh.indices.len() as u32);
        mesh.ranges = vec![0..first, first..first + 6, first + 6..end];
        mesh.vertices_mut();
        drop(mesh);
        for (slot, met) in [("front", FRONT), ("both", BOTH), ("back", [BACK[0], None])] {
            let mut worn = MaterialComponent::new("front");
            worn.materials = ["front", slot, "front"].map(String::from).to_vec();
            scene.world.set_material(id, Some(worn));
            assert_eq!(reach(&mut r, &scene, slot), met, "still {still}: {slot}");
            hits(&mut r, &scene, &eyes(500), slot);
        }
    }
}
