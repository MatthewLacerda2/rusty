use glam::Vec3;

use super::surface::{self, simplified, Surface};
use super::{Soup, MIN_TRIANGLES};

/// The least of what a part covers that a simplification may leave of it.
const KEPT: f32 = 0.95;

pub(super) struct Part {
    pub min: Vec3,
    pub max: Vec3,
    /// Square metres covered, seen along each axis.
    pub seen: Vec3,
    /// What dropped neighbours covered, so a crowd is not dropped one by one.
    pub lost: Vec3,
    pub surface: Option<Surface>,
    pub ground: bool,
    pub shape: Shape,
    /// Holds one of the piece's six outermost points: never dropped.
    pub pinned: bool,
}

pub(super) enum Shape {
    Mesh(Vec<u32>),
    Box,
}

impl Part {
    pub fn of_mesh(positions: &[[f32; 3]], indices: Vec<u32>) -> Self {
        let (mut min, mut max) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
        let (mut front, mut back) = (Vec3::ZERO, Vec3::ZERO);
        for tri in indices.chunks_exact(3) {
            let [a, b, c] = [tri[0], tri[1], tri[2]].map(|i| Vec3::from(positions[i as usize]));
            min = min.min(a).min(b).min(c);
            max = max.max(a).max(b).max(c);
            let facing = (b - a).cross(c - a) * 0.5;
            front += facing.max(Vec3::ZERO);
            back -= facing.min(Vec3::ZERO);
        }
        // A closed surface has as much of each, an open one only one.
        let seen = front.max(back).min(covered(min, max));
        let surface = Surface::of(positions, &indices, min, max);
        Self {
            min,
            max,
            seen,
            lost: Vec3::ZERO,
            surface,
            ground: surface.is_some_and(|s| s.is_ground(seen, min, max)),
            shape: Shape::Mesh(indices),
            pinned: false,
        }
    }

    pub fn boxed_with(&self, other: Option<&Self>) -> Self {
        let (seen, lost) = match other {
            Some(o) => (self.seen + o.seen, self.lost + o.lost),
            None => (self.seen, self.lost),
        };
        let other = other.unwrap_or(self);
        let (min, max) = (self.min.min(other.min), self.max.max(other.max));
        let around = covered(min, max);
        Self {
            min,
            max,
            seen: around,
            lost: (lost - (around - seen).max(Vec3::ZERO)).max(Vec3::ZERO),
            surface: None,
            ground: false,
            shape: Shape::Box,
            pinned: self.pinned || other.pinned,
        }
    }

    pub fn buried(&self) -> f32 {
        let ground = self.surface.filter(|_| self.ground);
        ground.map_or(0.0, |s| s.air_from_the_side())
    }

    pub fn triangles(&self) -> usize {
        match &self.shape {
            Shape::Mesh(indices) => indices.len() / 3,
            Shape::Box => box_triangles(covered(self.min, self.max)),
        }
    }
}

pub(super) fn covered(min: Vec3, max: Vec3) -> Vec3 {
    let s = max - min;
    Vec3::new(s.y * s.z, s.z * s.x, s.x * s.y)
}

pub(super) fn box_triangles(covered: Vec3) -> usize {
    covered.to_array().iter().filter(|&&c| c > 0.0).count() * 4
}

/// A part past the share of `budget` its area earns is simplified to it, so a hill stays a
/// hill; where that leaves spikes it stays whole, to be boxed.
pub(super) fn of(positions: &[[f32; 3]], indices: &[u32], budget: usize) -> Vec<Part> {
    let mut parts: Vec<Part> = split(positions.len(), indices)
        .into_iter()
        .map(|indices| Part::of_mesh(positions, indices))
        .collect();
    let total: f32 = parts.iter().map(|p| p.seen.element_sum()).sum();
    for part in &mut parts {
        let share = (budget as f32 * part.seen.element_sum() / total) as usize;
        if part.triangles() <= share.max(MIN_TRIANGLES) {
            continue;
        }
        let close = match share > MIN_TRIANGLES {
            true => close(positions, part, share),
            false => None,
        };
        if let Some(fewer) = close.or_else(|| surface::fewer(positions, part, share)) {
            *part = fewer;
        }
    }
    pin(&mut parts);
    parts
}

fn close(positions: &[[f32; 3]], part: &Part, share: usize) -> Option<Part> {
    let Shape::Mesh(indices) = &part.shape else {
        return None;
    };
    let fewer = Part::of_mesh(positions, simplified(positions, indices, share));
    (fewer.seen.element_sum() >= part.seen.element_sum() * KEPT).then_some(fewer)
}

fn pin(parts: &mut [Part]) {
    for axis in 0..3 {
        let low =
            (0..parts.len()).min_by(|&a, &b| parts[a].min[axis].total_cmp(&parts[b].min[axis]));
        let high =
            (0..parts.len()).min_by(|&a, &b| parts[b].max[axis].total_cmp(&parts[a].max[axis]));
        for i in [low, high].into_iter().flatten() {
            parts[i].pinned = true;
        }
    }
}

fn split(vertices: usize, indices: &[u32]) -> Vec<Vec<u32>> {
    let mut parent: Vec<u32> = (0..vertices as u32).collect();
    for tri in indices.chunks_exact(3) {
        for (a, b) in [(tri[0], tri[1]), (tri[1], tri[2])] {
            let (a, b) = (root(&mut parent, a), root(&mut parent, b));
            parent[a.max(b) as usize] = a.min(b);
        }
    }
    let mut part_of = vec![usize::MAX; vertices];
    let mut out: Vec<Vec<u32>> = Vec::new();
    for tri in indices.chunks_exact(3) {
        let part = &mut part_of[root(&mut parent, tri[0]) as usize];
        if *part == usize::MAX {
            *part = out.len();
            out.push(Vec::new());
        }
        out[*part].extend_from_slice(tri);
    }
    out
}

fn root(parent: &mut [u32], mut v: u32) -> u32 {
    while parent[v as usize] != v {
        parent[v as usize] = parent[parent[v as usize] as usize];
        v = parent[v as usize];
    }
    v
}

pub(super) fn soup(positions: &[[f32; 3]], parts: &[Part]) -> Soup {
    let mut out = Soup {
        positions: positions.to_vec(),
        indices: Vec::new(),
    };
    for part in parts {
        match &part.shape {
            Shape::Mesh(indices) => out.indices.extend_from_slice(indices),
            Shape::Box => push_box(&mut out, part.min, part.max),
        }
    }
    out
}

/// Corner `i` takes `max` on each axis whose bit is set.
const FACES: [[u32; 4]; 6] = [
    [0, 4, 6, 2],
    [1, 3, 7, 5],
    [0, 1, 5, 4],
    [2, 6, 7, 3],
    [0, 2, 3, 1],
    [4, 5, 7, 6],
];

fn push_box(out: &mut Soup, min: Vec3, max: Vec3) {
    let first = out.positions.len() as u32;
    let corner = |i: u32| {
        let pick = |axis: usize| {
            if i >> axis & 1 == 1 {
                max[axis]
            } else {
                min[axis]
            }
        };
        [pick(0), pick(1), pick(2)]
    };
    out.positions.extend((0..8).map(corner));
    let covered = covered(min, max);
    for (f, [a, b, c, d]) in FACES.into_iter().enumerate() {
        if covered[f / 2] > 0.0 {
            let quad = [a, b, c, a, c, d].map(|i| first + i);
            out.indices.extend(quad);
        }
    }
}
