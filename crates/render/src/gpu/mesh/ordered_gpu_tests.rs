//! The full mesh's list in the GPU's order, and what an upload takes it for.

use std::sync::Arc;

use rusty_asset::mesh_lods::MeshLods;
use rusty_components::MeshComponent;
use rusty_scene::create::{subdivided_geometry, Primitive};
use rusty_scene::Scene;

use super::gpu_tests::{apart, shot, stage, stand, RES};

fn sphere(name: &str, full: impl FnOnce(&[u32]) -> Vec<u32>) -> Scene {
    let (vertices, indices) = subdivided_geometry(Primitive::Sphere, 1).unwrap();
    let full = full(&indices);
    let mut mesh = MeshComponent::new(name, vertices, indices);
    let levels = Vec::new();
    mesh.lods = Some((mesh.revision, Arc::new(MeshLods { full, levels })));
    let mut scene = stage();
    stand(&mut scene, name, mesh, 0.0);
    scene
}

#[test]
fn gpu_the_ordered_list_is_what_draws_and_draws_the_same_picture() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let parsed = shot(&mut r, &sphere("Parsed", |_| Vec::new()));
    let turned = |list: &[u32]| list.rchunks_exact(3).flatten().copied().collect();
    let ordered = shot(&mut r, &sphere("Ordered", turned));
    assert_eq!(apart(&parsed, &ordered), 0, "other triangles, or none");
    // A list of no triangle: the mesh is gone only if the list is what was uploaded.
    let hollow = shot(&mut r, &sphere("Hollow", |list| vec![0; list.len()]));
    let gone = apart(&hollow, &shot(&mut r, &stage()));
    assert_eq!(gone, 0, "the parsed list was drawn");
    assert!(apart(&parsed, &hollow) > 300, "control: the sphere shows");
}
