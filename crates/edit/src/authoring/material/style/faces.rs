//! A slot's faces beyond their size: which way they stand, their UVs' scale, the strip a floor is
//! laid on.

use std::collections::BTreeMap;

use glam::{Vec2, Vec3};

const STEEP_COS: f32 = std::f32::consts::FRAC_1_SQRT_2;

struct Tri {
    at: [Vec3; 3],
    uv: [Vec2; 3],
    normal: Vec3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Standing {
    /// Share of the area more than 45° from flat, a ceiling being flat.
    pub upright: f32,
    /// UV units to a metre.
    pub uv_per_m: f32,
}

/// In UV units, which a style reads as metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Strip {
    pub width: f32,
    /// Where its near edges lie. A straight strip has one across it, and `None` along it.
    pub start: [Option<f32>; 2],
}

fn triangles<'a>(
    positions: &'a [Vec3],
    uvs: &'a [[f32; 2]],
    indices: &'a [u32],
) -> impl Iterator<Item = Tri> + 'a {
    indices.chunks_exact(3).filter_map(|t| {
        let at = |i: u32| positions.get(i as usize).copied().filter(|p| p.is_finite());
        let uv = |i: u32| {
            let uv = uvs.get(i as usize).copied().map(Vec2::from_array);
            uv.filter(|p| p.is_finite())
        };
        let at = [at(t[0])?, at(t[1])?, at(t[2])?];
        let normal = (at[1] - at[0]).cross(at[2] - at[0]);
        (normal.length() > 0.0).then_some(Tri {
            at,
            uv: [uv(t[0])?, uv(t[1])?, uv(t[2])?],
            normal,
        })
    })
}

fn uv_area(t: &Tri) -> f32 {
    (t.uv[1] - t.uv[0]).perp_dot(t.uv[2] - t.uv[0]).abs() * 0.5
}

pub(super) fn standing(positions: &[Vec3], uvs: &[[f32; 2]], indices: &[u32]) -> Option<Standing> {
    let (mut area, mut upright, mut drawn) = (0.0, 0.0, 0.0);
    for t in triangles(positions, uvs, indices) {
        let size = t.normal.length() * 0.5;
        area += size;
        drawn += uv_area(&t);
        if t.normal.normalize().y.abs() < STEEP_COS {
            upright += size;
        }
    }
    (area > 0.0).then(|| Standing {
        upright: upright / area,
        uv_per_m: (drawn / area).sqrt(),
    })
}

type Corner = [u32; 5];

/// Edges with their faces and UV length, and each face's patch, joined in the world and in UV.
type Patches = (BTreeMap<[Corner; 2], Vec<(usize, f32)>>, Vec<usize>);

fn patches(faces: &[Tri]) -> Patches {
    let corner = |t: &Tri, i: usize| -> Corner {
        let ([x, y, z], [u, v]) = (t.at[i].to_array(), t.uv[i].to_array());
        [x, y, z, u, v].map(|n| (n + 0.0).to_bits())
    };
    let mut edges: BTreeMap<_, Vec<(usize, f32)>> = BTreeMap::new();
    for (f, t) in faces.iter().enumerate() {
        for i in 0..3 {
            let j = (i + 1) % 3;
            let mut edge = [corner(t, i), corner(t, j)];
            edge.sort_unstable();
            let length = t.uv[i].distance(t.uv[j]);
            edges.entry(edge).or_default().push((f, length));
        }
    }
    let mut patch: Vec<usize> = (0..faces.len()).collect();
    for sharing in edges.values() {
        for pair in sharing.windows(2) {
            let (a, b) = (root(&mut patch, pair[0].0), root(&mut patch, pair[1].0));
            patch[a.max(b)] = a.min(b);
        }
    }
    let of = (0..faces.len()).map(|f| root(&mut patch, f)).collect();
    (edges, of)
}

pub(super) fn strip(positions: &[Vec3], uvs: &[[f32; 2]], indices: &[u32]) -> Option<Strip> {
    let up: Vec<Tri> = triangles(positions, uvs, indices)
        .filter(|t| t.normal.normalize().y > STEEP_COS && uv_area(t) > 0.0)
        .collect();
    let (edges, of) = patches(&up);
    let mut areas: BTreeMap<usize, f32> = BTreeMap::new();
    for (t, &p) in up.iter().zip(&of) {
        *areas.entry(p).or_default() += uv_area(t);
    }
    let (&widest, &area) = areas.iter().max_by(|a, b| a.1.total_cmp(b.1))?;
    let mine = up.iter().zip(&of).filter(|(_, &p)| p == widest);
    let corners: Vec<Vec2> = mine.flat_map(|(t, _)| t.uv).collect();
    let low = corners.iter().copied().reduce(Vec2::min)?;
    let span = corners.iter().copied().reduce(Vec2::max)? - low;
    if area >= 0.98 * span.x * span.y {
        let across_u = span.x <= span.y;
        return Some(Strip {
            width: span.min_element(),
            start: [across_u.then_some(low.x), (!across_u).then_some(low.y)],
        });
    }
    // Round a block or a corner: joints must meet both its edges.
    let rim = edges
        .iter()
        .filter(|(_, by)| by.len() == 1 && of[by[0].0] == widest);
    let rim: Vec<_> = rim.map(|(edge, by)| (*edge, by[0].1)).collect();
    let outline: f32 = rim.iter().map(|(_, length)| length).sum();
    let ends = outline * outline - 16.0 * area;
    let width = match loops(&rim) {
        1 if ends >= 0.0 => (outline - ends.sqrt()) / 4.0,
        _ => 2.0 * area / outline,
    };
    (width.is_finite() && width > 0.0).then_some(Strip {
        width,
        start: [Some(low.x), Some(low.y)],
    })
}

/// A closed strip has two outlines.
fn loops(rim: &[([Corner; 2], f32)]) -> usize {
    let mut index: BTreeMap<Corner, usize> = BTreeMap::new();
    for corner in rim.iter().flat_map(|(edge, _)| edge) {
        let next = index.len();
        index.entry(*corner).or_insert(next);
    }
    let mut joined: Vec<usize> = (0..index.len()).collect();
    for ([a, b], _) in rim {
        let (a, b) = (root(&mut joined, index[a]), root(&mut joined, index[b]));
        joined[a.max(b)] = a.min(b);
    }
    (0..joined.len()).filter(|&i| joined[i] == i).count()
}

fn root(parent: &mut [usize], mut i: usize) -> usize {
    while parent[i] != i {
        parent[i] = parent[parent[i]];
        i = parent[i];
    }
    i
}

#[cfg(test)]
#[path = "faces_tests.rs"]
mod tests;
