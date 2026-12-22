//! Each triangle carries its own flags and its mesh's run, and an empty bake is a tree every ray
//! misses.

use glam::Vec3;

use super::{BakeTree, BLOCKS, NONE, RUN, SEEN};
use rusty_components::ShadowCasting;
use rusty_lighting::lightmap::{triangles, BakeRun, BakeScene};

#[test]
fn a_triangle_carries_its_flags_and_its_run() {
    let mut scene = super::gpu_tests::room();
    let two = |albedo: f32| BakeRun {
        end: 3,
        albedo: Vec3::splat(albedo),
        emissive: Vec3::X * albedo,
        occludes: true,
        two_sided: false,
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
fn an_empty_bake_is_a_tree_of_nothing() {
    let tree = BakeTree::build(&BakeScene::default());
    assert_eq!((tree.header.root, tree.tris.len()), (NONE, 0));
    assert!(tree.bytes() > 0, "every binding holds one item");
}
