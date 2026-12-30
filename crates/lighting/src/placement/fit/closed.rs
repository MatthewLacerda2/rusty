use glam::Vec3;

use crate::lightmap::BakeMesh;
use rusty_core::collections::Map;

type Place = [u32; 3];

pub(super) fn closed(mesh: &BakeMesh) -> Vec<bool> {
    surfaces(&mesh.positions, mesh.indices.as_chunks().0)
}

/// By triangle, whether it is part of a surface with no rim: every edge is run back along by
/// another triangle. Such a surface has a solid behind it, even drawn from both sides; a sheet,
/// or a block with a face missing, has none.
pub(in crate::placement) fn surfaces(positions: &[Vec3], triangles: &[[u32; 3]]) -> Vec<bool> {
    // By place: an import splits a corner whose normals differ.
    let place = |&i: &u32| (positions[i as usize] + Vec3::ZERO).to_array();
    let corners: Vec<[Place; 3]> = (triangles.iter())
        .map(|t| [0, 1, 2].map(|k| place(&t[k]).map(f32::to_bits)))
        .collect();
    let edges = |t: usize| [0, 1, 2].map(|k| (corners[t][k], corners[t][(k + 1) % 3]));
    // One with no area would close a rim it lies along.
    let mut closed: Vec<bool> = (corners.iter())
        .map(|[a, b, c]| a != b && b != c && c != a)
        .collect();
    let mut along: Map<(Place, Place), Vec<usize>> = Map::default();
    for t in (0..corners.len()).filter(|&t| closed[t]) {
        for edge in edges(t) {
            along.entry(edge).or_default().push(t);
        }
    }
    let mut left: Map<(Place, Place), usize> =
        along.iter().map(|(&edge, on)| (edge, on.len())).collect();
    let met = |left: &Map<_, usize>, (a, b)| left.get(&(b, a)).is_some_and(|&n| n > 0);
    // From the rims inward: a triangle gone may leave its neighbours an edge short.
    let mut look: Vec<usize> = (0..corners.len()).collect();
    while let Some(t) = look.pop() {
        if !closed[t] || edges(t).into_iter().all(|e| met(&left, e)) {
            continue;
        }
        closed[t] = false;
        for (a, b) in edges(t) {
            if let Some(n) = left.get_mut(&(a, b)) {
                *n -= 1;
            }
            look.extend(along.get(&(b, a)).into_iter().flatten());
        }
    }
    closed
}
