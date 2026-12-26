//! What a warm-up makes of mesh trees a kept scene holds: the same trees, not built again.

use std::sync::Arc;

use crate::rays::trace_gpu_tests::level;
use crate::rays::MeshTree;
use crate::scene::ray_mesh_id;
use crate::warm::Warming;
use crate::{MeshId, Renderer};
use rusty_components::mesh::MeshRevision;
use rusty_components::SsrTracing;
use rusty_scene::create::{create_entity, default_post_processing, Primitive};
use rusty_scene::Scene;

type Trees = Vec<((MeshId, MeshRevision), Arc<MeshTree>)>;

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

fn warmed(r: &mut Renderer, scene: &Scene) {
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

fn kept(r: &Renderer, scene: &Scene) -> Trees {
    let tree = &r.retained.scene(scene.id()).expect("kept").rays;
    let named = |h| r.retained.meshes.id(h).clone();
    let trees = tree.meshes.iter();
    trees
        .map(|(&h, (rev, t))| ((named(h), *rev), t.clone()))
        .collect()
}

#[test]
fn gpu_a_warm_up_shares_the_trees_the_world_holds_and_builds_only_the_rest() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(8, 8) else {
        return;
    };
    let world = kit();
    assert_eq!(traced(&mut r, &world), 3, "the plane, the box, the shape");
    let held = kept(&r, &world);
    assert!(held.iter().any(|((id, _), _)| *id == ray_mesh_id("Sphere")));

    let mut next = kit();
    let new = create_entity(&mut next, "New", Some(Primitive::Capsule));
    next.world.set_static(new, true);
    warmed(&mut r, &next);
    assert_eq!(r.retained.ray_meshes.len(), 4, "and the capsule's");
    for (key, tree) in &held {
        let ahead = &r.retained.ray_meshes[key];
        assert!(Arc::ptr_eq(ahead, tree), "{:?} is built again", key.0);
    }
    // A load that replaces the World: its own tree starts empty.
    assert_eq!(traced(&mut r, &next), 0, "nothing left to its first frame");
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
    let plane = next.world.ids_with_mesh()[0];
    let mut mesh = next.world.mesh_mut(plane).unwrap();
    mesh.revision = MeshRevision::next();
    let key = (MeshId::from_mesh(&mesh), mesh.revision);
    drop(mesh);
    let held = kept(&r, &world);
    let (_, old) = held.iter().find(|((id, _), _)| *id == key.0).unwrap();
    warmed(&mut r, &next);
    let ahead = &r.retained.ray_meshes[&key];
    assert!(!Arc::ptr_eq(ahead, old), "the old revision's tree");
}
