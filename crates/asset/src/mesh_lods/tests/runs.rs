use std::collections::BTreeMap;

use super::shapes::sphere;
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
fn a_level_is_in_an_order_that_shades_fewer_vertices() {
    let sub = levelled(sphere());
    let shaded = |list: &[u32]| {
        meshopt::analyze_vertex_cache(list, sub.vertices.len(), 16, 0, 0).vertices_transformed
    };
    for level in levels(&sub) {
        // The simplifier keeps the full mesh's order: sorting puts one like it back.
        let mut plain: Vec<&[u32]> = level.indices.chunks_exact(3).collect();
        plain.sort_unstable();
        assert!(shaded(&level.indices) < shaded(&plain.concat()));
    }
}

#[test]
fn a_clustered_mesh_gets_levels_and_keeps_its_clusters() {
    let big = super::shapes::Shape::default().cube(glam::Vec3::ZERO, 2.0, 32);
    let mut sub = big.sub_mesh();
    crate::clusters::apply(&mut sub);
    assert!(sub.clusters.is_some());
    let clustered = sub.indices.clone();
    let sub = levelled(sub);
    assert!(sub.indices == clustered);
    assert_eq!(levels(&sub).len(), 7);
}
