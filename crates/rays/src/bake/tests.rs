//! Each triangle carries its own flags and its mesh's run, and an empty bake is a tree every ray
//! misses.

use glam::Vec3;

use super::runs::{MULTIPLIES, TWO_SIDED};
use super::{BakeTree, BLOCKS, CUT, DIMS, FILTERS, GLOWS, NONE, RUN, SEEN};
use rusty_components::ShadowCasting;
use rusty_lighting::lightmap::{triangles, BakeRun, BakeScene, Skin};

#[test]
fn a_triangle_carries_its_flags_and_its_run() {
    let mut scene = super::gpu_tests::room();
    let two = |albedo: f32| BakeRun {
        end: 3,
        albedo: Vec3::splat(albedo),
        emissive: Vec3::X * albedo,
        occludes: true,
        two_sided: false,
        ..Default::default()
    };
    let last = scene.meshes.last_mut().expect("the room has meshes");
    last.runs = vec![two(0.1), BakeRun { end: 6, ..two(0.9) }];
    let tree = BakeTree::build(&scene);
    let soup = triangles(&scene);
    assert_eq!(tree.tris.len(), soup.len());
    for t in &tree.tris {
        let tri = &soup[t.tri as usize];
        assert_eq!(t.word & SEEN != 0, tri.seen);
        assert_eq!(t.word & BLOCKS != 0, tri.blocks);
        let mesh = &scene.meshes[tri.mesh as usize];
        let run = tree.runs[(t.word & RUN) as usize];
        assert_eq!(run.albedo, mesh.run_at(tri.first).albedo.to_array());
        assert_eq!(run.emission, mesh.run_at(tri.first).emissive.to_array());
    }
    let casting = |c| scene.meshes.iter().any(|m| m.cast_shadows == c);
    assert!(casting(ShadowCasting::Off) && casting(ShadowCasting::ShadowsOnly));
}

#[test]
fn a_glowing_glass_run_is_in_the_tree_and_stops_nothing() {
    let mut scene = super::gpu_tests::room();
    let solid = BakeTree::build(&scene);
    assert_eq!(solid.header.glowing, 0);
    let run = &mut scene.meshes[0].runs[0];
    (run.occludes, run.two_sided) = (false, true);
    let clear = BakeTree::build(&scene);
    assert_eq!(clear.tris.len(), solid.tris.len() - 2, "clear glass is out");
    scene.meshes[0].runs[0].emissive = Vec3::X;
    let tree = BakeTree::build(&scene);
    let glowing: Vec<_> = tree.tris.iter().filter(|t| t.word & GLOWS != 0).collect();
    assert_eq!((glowing.len(), tree.header.glowing), (2, 2));
    for t in glowing {
        assert_eq!(t.word & (SEEN | BLOCKS), 0);
        assert_eq!(tree.runs[(t.word & RUN) as usize].flags, TWO_SIDED);
    }
}

#[test]
fn a_pane_tints_the_rays_its_mesh_shows_to_and_stops_none() {
    let mut scene = super::gpu_tests::room();
    for mesh in &mut scene.meshes {
        mesh.runs[0].occludes = false;
        mesh.runs[0].skin = Skin::Pane {
            opacity: 0.25,
            multiplies: true,
        };
    }
    let soup = triangles(&scene);
    let tree = BakeTree::build(&scene);
    assert_eq!(tree.header.panes as usize, soup.len());
    for t in &tree.tris {
        let mode = scene.meshes[soup[t.tri as usize].mesh as usize].cast_shadows;
        assert_eq!(t.word & (SEEN | BLOCKS | GLOWS | CUT), 0);
        assert_eq!(t.word & FILTERS != 0, mode != ShadowCasting::ShadowsOnly);
        assert_eq!(t.word & DIMS != 0, mode != ShadowCasting::Off);
        let run = tree.runs[(t.word & RUN) as usize];
        assert_eq!((run.opacity, run.flags), (0.25, MULTIPLIES));
    }
}

#[test]
fn an_empty_bake_is_a_tree_of_nothing() {
    let tree = BakeTree::build(&BakeScene::default());
    assert_eq!((tree.header.root, tree.tris.len()), (NONE, 0));
    assert!(tree.bytes() > 0, "every binding holds one item");
}
