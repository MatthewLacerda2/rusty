//! What a warm-up makes of meshes a kept scene holds: copied from its buffers, not built again.

use super::Ready;
use crate::rays::fixtures::level;
use crate::rays::step::on_each_path;
use crate::rays::step::step;
use crate::rays::Path;
use crate::scene::ray_mesh_id;
use crate::warm::Warming;
use crate::{MeshId, Renderer};
use rusty_components::mesh::MeshRevision;
use rusty_components::SsrTracing;
use rusty_scene::create::{create_entity, default_post_processing, Primitive};
use rusty_scene::{Scene, SceneId};

/// The level, its first solid hit as a sphere.
fn kit() -> Scene {
    let mut scene = level();
    let first = scene.world.ids_with_mesh()[1];
    scene.world.mesh_mut(first).unwrap().ray_mesh = Some("Sphere".into());
    let camera = scene.add_entity("Camera".into());
    let mut volume = default_post_processing();
    (volume.ssr.active, volume.ssr.tracing) = (true, SsrTracing::Mixed);
    scene.world.set_post_processing(camera, Some(volume));
    scene
}

pub(super) fn warmed(r: &mut Renderer, scene: &Scene) {
    let sparse = r#"{"entities": [], "next_entity_id": 1, "selected_entity_id": null}"#;
    let mut data = rusty_scene::parse_scene_text(sparse, "kit.scene").expect("a sparse scene");
    data.entities = scene.world.collect_entities();
    let mut warming = Warming::plan(&data);
    while r.warm_step(&data, &mut warming) {}
}

fn traced(r: &mut Renderer, scene: &Scene) -> u32 {
    r.frame_counters = Default::default();
    r.extract_scene(scene);
    r.ray_tree(scene).expect("extracted");
    r.frame_counters.ray_mesh_builds
}

fn plane(scene: &Scene) -> (MeshId, MeshRevision) {
    let plane = scene.world.mesh(scene.world.ids_with_mesh()[0]).unwrap();
    (MeshId::from_mesh(&plane), plane.revision)
}

/// The scene the warm-up counts on for the mesh; `None` when it built its tree.
fn from(r: &Renderer, key: &(MeshId, MeshRevision)) -> Option<SceneId> {
    match &r.retained.ray_meshes.trees[key] {
        Ready::Held { scene, .. } => Some(*scene),
        Ready::Built(_) => None,
    }
}

#[test]
fn gpu_a_warm_up_builds_only_what_no_scene_s_buffers_can_give_the_next() {
    on_each_path(|r| {
        let world = kit();
        assert_eq!(traced(r, &world), 3, "the plane, the box, the shape");
        let mut next = kit();
        let new = create_entity(&mut next, "New", Some(Primitive::Capsule));
        next.world.set_static(new, true);
        warmed(r, &next);
        let trees = &r.retained.ray_meshes.trees;
        assert_eq!(trees.len(), 4, "and the capsule's");
        assert!(trees.keys().any(|(id, _)| *id == ray_mesh_id("Sphere")));
        let built = trees.values().filter(|t| matches!(t, Ready::Built(_)));
        // The shader's nodes hold where they are.
        let hardware = r.ray_path() == Path::Hardware;
        assert_eq!(built.count(), if hardware { 1 } else { 4 });
        // A load that replaces the World: its own tree starts empty.
        assert_eq!(traced(r, &next), 0, "nothing left to its first frame");
        // As when the old scene is let go of, with the copies on their way.
        r.retained.scene_mut(world.id()).unwrap().rays = Default::default();
        step(r, &next);
        // A piece of meshes the World holds.
        warmed(r, &kit());
        let id = next.world.ids_with_mesh()[0];
        next.world.transform_mut(id).unwrap().position.y -= 0.1;
        step(r, &next);
        assert!(r.retained.ray_meshes.trees.is_empty(), "none left over");
    });
}

/// A file read again: the same id at a new revision.
#[test]
fn gpu_a_warm_up_builds_a_held_mesh_at_a_new_revision() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(8, 8) else {
        return;
    };
    let world = kit();
    traced(&mut r, &world);
    let mut next = kit();
    let id = next.world.ids_with_mesh()[0];
    next.world.mesh_mut(id).unwrap().revision = MeshRevision::next();
    warmed(&mut r, &next);
    assert_eq!(from(&r, &plane(&next)), None, "not the old revision's");
}

#[test]
fn gpu_a_mesh_a_warm_up_counts_on_stays_when_all_that_drew_it_left() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(8, 8) else {
        return;
    };
    if !r.trace_through(Path::Hardware) {
        return;
    }
    let mut world = kit();
    traced(&mut r, &world);
    let key = plane(&world);
    let next = kit();
    warmed(&mut r, &next);
    assert_eq!(from(&r, &key), Some(world.id()));
    let id = world.world.ids_with_mesh()[0];
    let mesh = world.world.mesh(id).unwrap().clone();
    world.world.set_mesh(id, None);
    r.gpu_meshes.remove(&key.0);
    assert_eq!(traced(&mut r, &world), 0);
    world.world.set_mesh(id, Some(mesh));
    assert_eq!(traced(&mut r, &world), 0, "back, and built by nobody");
    r.retained.ray_meshes = Default::default();
    world.world.set_mesh(id, None);
    r.gpu_meshes.remove(&key.0);
    traced(&mut r, &world);
    let kept = r.retained.scene(world.id()).unwrap().rays.mesh_count();
    assert_eq!(kept, 2, "let go of once no warm-up does");
}
