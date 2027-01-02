use glam::Vec3;

use super::tests::{holds, rows, solids_at};
use crate::lod::mesh_levels::fixture::{balls, eye};
use crate::test_gpu::headless_or_skip;
use rusty_components::MaterialComponent;

/// A row of static balls from 4 to 82 m, each in two runs, the second level empty of one.
#[test]
fn gpu_kept_rows_draw_the_levels_their_items_would() {
    let Some(mut r) = headless_or_skip(32, 32) else {
        return;
    };
    let at: Vec<Vec3> = (0..40)
        .map(|i| Vec3::new(0.0, 0.0, -2.0 * i as f32))
        .collect();
    let (mut scene, ids) = balls(&at);
    scene.materials.insert("red".into(), Default::default());
    scene.materials.insert("blue".into(), Default::default());
    for &id in &ids {
        let mut mesh = scene.world.mesh_mut(id).unwrap();
        let (revision, mut lods) = mesh.lods.take().unwrap();
        let split = |count: u32| count / 6 * 3;
        let full = mesh.indices.len() as u32;
        mesh.ranges = vec![0..split(full), split(full)..full];
        let levels = &mut std::sync::Arc::make_mut(&mut lods).levels;
        for (at, level) in levels.iter_mut().enumerate() {
            let count = level.indices.len() as u32;
            let first = if at == 1 { count } else { split(count) };
            level.runs = vec![0..first, first..count];
        }
        mesh.lods = Some((revision, lods));
        drop(mesh);
        let worn = vec!["red".to_string(), "blue".to_string()];
        scene
            .world
            .set_material(id, Some(MaterialComponent { materials: worn }));
        scene.world.set_static(id, true);
    }
    let _ = crate::scene::fixture::frame(&mut r, &scene);
    assert_eq!(rows(&r, &scene).len(), ids.len());
    holds(&mut r, &scene, "levels");
    let drawn = solids_at(&mut r, &scene, &eye(4.0));
    let mut runs: Vec<_> = drawn.draws.opaque.iter().map(|b| b.key.indices).collect();
    runs.sort();
    runs.dedup();
    assert!(runs.len() > 6, "several levels at once: {runs:?}");
    assert!(runs.iter().all(|run| run.len() > 0));
    assert_eq!(drawn.visible, 40);
    let instances = drawn.draws.instances.len();
    assert!(
        instances < 2 * ids.len() && instances > ids.len(),
        "a level draws one run"
    );
    scene.selected_entity_id = Some(ids[39]);
    let ringed = solids_at(&mut r, &scene, &eye(4.0)).draws;
    let full = scene.world.mesh(ids[39]).unwrap().indices.len() as u32;
    assert_eq!(ringed.outline.len(), 2, "a ring for each run");
    let coarser = |draw: &crate::draw::batch::LoneDraw| draw.indices.start >= full;
    assert!(ringed.outline.iter().all(coarser), "at the level drawn");
}
