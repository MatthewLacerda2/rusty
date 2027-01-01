use std::collections::BTreeMap;

use super::shapes::{cube, sphere};
use super::{at, levelled, levels};
use crate::mesh_data::SubMesh;
use crate::MaterialRange;

/// `sub` in two materials, the second from triangle `from`.
fn two_materials(mut sub: SubMesh, from: u32) -> SubMesh {
    let end = sub.indices.len() as u32;
    let range = |indices, m| MaterialRange {
        indices,
        material: Some(m),
    };
    sub.ranges = vec![range(0..from * 3, 0), range(from * 3..end, 1)];
    sub
}

/// Every edge between two places, by how many triangles have it.
fn edges(sub: &SubMesh, triangles: &[u32]) -> BTreeMap<[[u32; 3]; 2], usize> {
    let place = |i: u32| (at(sub, i) + 0.0).to_array().map(f32::to_bits);
    let mut out = BTreeMap::new();
    for t in triangles.chunks_exact(3) {
        for (a, b) in [(0, 1), (1, 2), (2, 0)] {
            let mut edge = [place(t[a]), place(t[b])];
            edge.sort_unstable();
            if edge[0] != edge[1] {
                *out.entry(edge).or_default() += 1;
            }
        }
    }
    out
}

#[test]
fn two_materials_still_meet_at_every_level() {
    let sub = levelled(two_materials(sphere(), 900));
    assert!(levels(&sub).len() >= 3);
    for level in levels(&sub) {
        assert_eq!(level.runs.len(), 2);
        assert!(!level.runs[0].is_empty() && !level.runs[1].is_empty());
        let open = edges(&sub, &level.indices)
            .values()
            .filter(|n| *n % 2 == 1)
            .count();
        assert_eq!(open, 0, "{} triangles", level.indices.len() / 3);
    }
}

#[test]
fn the_gpus_order_holds_each_runs_own_triangles() {
    let sub = levelled(two_materials(cube(), 700));
    let full = &sub.lods.as_ref().unwrap().full;
    assert_ne!(full[..], sub.indices[..], "reordered");
    let sorted = |list: &[u32]| {
        let turned = |t: &[u32]| {
            let first = (0..3).min_by_key(|&k| t[k]).unwrap();
            [0, 1, 2].map(|k| t[(first + k) % 3])
        };
        let mut all: Vec<[u32; 3]> = list.chunks_exact(3).map(turned).collect();
        all.sort_unstable();
        all
    };
    for run in [0..2100, 2100..full.len()] {
        assert_eq!(sorted(&full[run.clone()]), sorted(&sub.indices[run]));
    }
    let misses = |list: &[u32]| {
        meshopt::analyze_vertex_cache(list, sub.vertices.len(), 16, 0, 0).vertices_transformed
    };
    assert!(misses(full) < misses(&sub.indices), "fewer vertices shaded");
}

#[test]
fn a_clustered_mesh_keeps_its_clusters_order_and_gets_levels() {
    let big = super::shapes::Shape::default().cube(glam::Vec3::ZERO, 2.0, 32);
    let mut sub = big.sub_mesh();
    crate::clusters::apply(&mut sub);
    assert!(sub.clusters.is_some());
    let sub = levelled(sub);
    assert!(sub.lods.as_ref().unwrap().full.is_empty());
    assert_eq!(levels(&sub).len(), 7);
}
