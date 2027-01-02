use std::sync::Arc;

use super::super::{BakeTree, BakeTri};
use super::cornell::{cornell, ALL};
use super::estimate::VramEstimate;
use super::sources::picked;
use rusty_asset::sidecar::WrapMode;
use rusty_components::MaterialAsset;
use rusty_lighting::lightmap::{source_table, AlphaMap, BakeScene, Cutout, Paint, Skin};

/// The upload's bytes, resident and staged.
fn uploaded(scene: &BakeScene) -> (u64, u64) {
    let table = source_table(scene);
    let picked = picked(scene, &table);
    let lamps = 2 * size_of_val(&picked.lamps[..]);
    let glow = size_of_val(&picked.emitters[..]) + size_of_val(&picked.tris[..]);
    let tree = BakeTree::with_emitters(scene, &table.run_emitters);
    (2 * tree.bytes(), 2 * (lamps + glow) as u64)
}

/// `n` Cornell boxes in a row.
fn row(n: usize) -> BakeScene {
    let mut scene = cornell(ALL);
    let one = scene.clone();
    for i in 1..n {
        let along = glam::Vec3::X * 10.0 * i as f32;
        let mut more = one.clone();
        for p in more.meshes.iter_mut().flat_map(|m| &mut m.positions) {
            *p += along;
        }
        scene.meshes.extend(more.meshes);
        scene.lights.extend(more.lights);
    }
    scene
}

#[test]
fn the_estimate_covers_the_tree_and_the_sources_at_one_box_and_at_many() {
    for n in [1, 200] {
        let scene = row(n);
        let (tree, lights) = uploaded(&scene);
        let e = VramEstimate::of(&scene);
        // The header is a uniform's few bytes, under the node the count rounds up by.
        assert!(
            e.tree >= tree && e.tree < 3 * tree,
            "{n}: {} {tree}",
            e.tree
        );
        assert!(
            e.lights >= lights && e.lights < 3 * lights,
            "{n}: {} {lights}",
            e.lights
        );
        assert_eq!(e.rows().iter().map(|r| r.1).sum::<u64>(), e.peak());
        assert!(e.rows().is_sorted_by(|a, b| a.1 >= b.1), "largest first");
        let tris = rusty_lighting::lightmap::triangles(&scene).len() * size_of::<BakeTri>();
        assert_eq!(
            e.largest,
            ("triangles", tris as u64),
            "exact, so it may refuse"
        );
    }
}

#[test]
fn an_empty_scene_and_a_run_that_blocks_nothing_still_estimate() {
    let none = VramEstimate::of(&BakeScene::default());
    assert!(none.peak() > none.device);
    let mut glass = cornell(ALL);
    for run in glass.meshes.iter_mut().flat_map(|m| &mut m.runs) {
        run.occludes = false;
    }
    let (solid, glass) = (cornell(ALL), VramEstimate::of(&glass));
    assert!(
        glass.tree < VramEstimate::of(&solid).tree,
        "no triangle of glass is traced"
    );
}

#[test]
fn glowing_glass_is_counted_as_it_is_uploaded() {
    let mut scene = row(200);
    for run in scene.meshes.iter_mut().flat_map(|m| &mut m.runs) {
        (run.occludes, run.emissive) = (false, glam::Vec3::ONE);
    }
    let ((tree, lights), e) = (uploaded(&scene), VramEstimate::of(&scene));
    assert!(
        e.tree >= tree && e.lights >= lights,
        "{e:?} {tree} {lights}"
    );
}

/// Two hundred fences over one map upload it once.
#[test]
fn cutout_maps_are_counted_as_they_are_uploaded() {
    let map = AlphaMap::new((601, 401), WrapMode::Repeat, |_, _| 0);
    let cut = Cutout::of(&MaterialAsset::default(), Some(Arc::new(map)));
    let mut scene = row(200);
    let plain = uploaded(&scene).0;
    for run in scene.meshes.iter_mut().flat_map(|m| &mut m.runs) {
        run.skin = Skin::Cut(cut.clone());
    }
    let (tree, e) = (uploaded(&scene).0, VramEstimate::of(&scene));
    let runs = scene.meshes.len() as u64;
    let words = 601u64 * 401 / 4 + 1 + runs * (4 + 2 * 9);
    assert_eq!(tree - plain, 2 * 4 * (words - 1), "less the bound word");
    assert!(e.tree >= tree, "{e:?} {tree}");
    assert!(e.largest.1 >= 4 * words, "{:?}", e.largest);
}

#[test]
fn shader_colours_are_counted_as_they_are_uploaded() {
    let paint = Arc::new(Paint::of(&[4, 4], &[Default::default(); 20]));
    let mut scene = row(200);
    let plain = uploaded(&scene).0;
    for run in scene.meshes.iter_mut().flat_map(|m| &mut m.runs) {
        run.paint = Some(paint.clone());
    }
    let (tree, e) = (uploaded(&scene).0, VramEstimate::of(&scene));
    let words = scene.meshes.len() as u64 * 2 * (2 + 20);
    assert_eq!(tree - plain, 2 * 4 * (words - 1), "less the bound word");
    assert!(e.tree >= tree, "{e:?} {tree}");
}
