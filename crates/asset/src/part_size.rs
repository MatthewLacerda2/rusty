//! A part: faces sharing an edge (positions welded) that turn under 30° from each
//! other. Its width is 2 × area ÷ outline. `docs/api/Material.md` says what that
//! misreads.

use glam::Vec3;
use std::collections::BTreeMap;

const SAME_PART_COS: f32 = 0.866_025;
const UP_COS: f32 = std::f32::consts::FRAC_1_SQRT_2;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PartSize {
    /// A tenth of the area lies on parts no wider.
    pub w10: f32,
    pub w50: f32,
    /// Share of the area within 45° of +Y.
    pub up: f32,
}

struct Face {
    corners: [Vec3; 3],
    normal: Vec3,
    area: f32,
}

type Point = [u32; 3];

/// Adding zero makes `-0.0` the same point as `0.0`.
fn point(p: Vec3) -> Point {
    (p + Vec3::ZERO).to_array().map(f32::to_bits)
}

/// `None` where the triangles cover no area. The same triangles give the same
/// numbers in any order.
pub fn measure(positions: &[Vec3], indices: &[u32]) -> Option<PartSize> {
    let faces = faces(positions, indices);
    let total: f32 = faces.iter().map(|f| f.area).sum();
    if !(total > 0.0 && total.is_finite()) {
        return None;
    }
    let up: f32 = (faces.iter().filter(|f| f.normal.y > UP_COS))
        .map(|f| f.area)
        .sum();
    let parts = widths(&faces);
    let listed: f32 = parts.iter().map(|p| p.1).sum();
    let at = |share: f32| {
        let mut covered = 0.0;
        let found = parts.iter().find(|(_, area)| {
            covered += area;
            covered >= share * listed
        });
        found.or(parts.last()).map_or(0.0, |p| p.0)
    };
    Some(PartSize {
        w10: at(0.1),
        w50: at(0.5),
        up: (up / total).min(1.0),
    })
}

/// Canonical order, so no sum depends on the mesh's.
fn faces(positions: &[Vec3], indices: &[u32]) -> Vec<Face> {
    let mut faces: Vec<Face> = indices
        .chunks_exact(3)
        .filter_map(|t| {
            let at = |i: u32| positions.get(i as usize).copied().filter(|p| p.is_finite());
            let mut corners = [at(t[0])?, at(t[1])?, at(t[2])?];
            let first = (0..3).min_by_key(|&i| point(corners[i]))?;
            corners.rotate_left(first);
            let cross = (corners[1] - corners[0]).cross(corners[2] - corners[0]);
            let area = cross.length() * 0.5;
            (area > 0.0 && area.is_finite()).then(|| Face {
                corners,
                normal: cross.normalize(),
                area,
            })
        })
        .collect();
    faces.sort_by_key(|f| f.corners.map(point));
    faces
}

fn widths(faces: &[Face]) -> Vec<(f32, f32)> {
    let mut edges: BTreeMap<[Point; 2], Vec<usize>> = BTreeMap::new();
    for (f, face) in faces.iter().enumerate() {
        for i in 0..3 {
            let mut edge = [point(face.corners[i]), point(face.corners[(i + 1) % 3])];
            edge.sort_unstable();
            edges.entry(edge).or_default().push(f);
        }
    }
    let mut parent: Vec<usize> = (0..faces.len()).collect();
    for sharing in edges.values() {
        for (i, &a) in sharing.iter().enumerate() {
            for &b in &sharing[i + 1..] {
                if faces[a].normal.dot(faces[b].normal) >= SAME_PART_COS {
                    let (a, b) = (root(&mut parent, a), root(&mut parent, b));
                    parent[a.max(b)] = a.min(b);
                }
            }
        }
    }
    let part: Vec<usize> = (0..faces.len()).map(|f| root(&mut parent, f)).collect();
    let mut area = vec![0.0f32; faces.len()];
    let mut outline = vec![0.0f32; faces.len()];
    for (face, &p) in faces.iter().zip(&part) {
        area[p] += face.area;
    }
    for (edge, sharing) in &edges {
        let length = Vec3::from_array(edge[0].map(f32::from_bits))
            .distance(Vec3::from_array(edge[1].map(f32::from_bits)));
        let mut owners: Vec<usize> = sharing.iter().map(|&f| part[f]).collect();
        owners.sort_unstable();
        for run in owners.chunk_by(|a, b| a == b) {
            if run.len() == 1 {
                outline[run[0]] += length;
            }
        }
    }
    let mut parts: Vec<(f32, f32)> = (area.iter().zip(&outline))
        .filter(|(area, _)| **area > 0.0)
        // A closed part has no outline: it is as wide as it gets.
        .map(|(&a, &o)| (if o > 0.0 { 2.0 * a / o } else { a.sqrt() }, a))
        .collect();
    parts.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    parts
}

fn root(parent: &mut [usize], mut i: usize) -> usize {
    while parent[i] != i {
        parent[i] = parent[parent[i]];
        i = parent[i];
    }
    i
}

#[cfg(test)]
#[path = "part_size_tests.rs"]
mod tests;
