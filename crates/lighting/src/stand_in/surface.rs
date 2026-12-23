//! Open ground: one side to be seen and air above it, which a box would fill up to the peak.

use glam::Vec3;

use rusty_asset::simplify::simplify;
use rusty_core::collections::Map;

use super::parts::{Part, Shape};

const OUTLINE: f32 = 0.99;
/// The least share of its depth that is air.
const FILLED: f32 = 0.1;
/// Less of what is seen of a part is the missing floor of a building.
const OPEN: f32 = 0.3;

#[derive(Clone, Copy)]
pub(super) struct Surface {
    axis: usize,
    /// Negative for one that faces down the axis.
    area: f32,
    /// Mean metres in front of it, inside its bounds.
    air: f32,
}

impl Surface {
    pub fn of(positions: &[[f32; 3]], indices: &[u32], min: Vec3, max: Vec3) -> Option<Self> {
        let (mut net, mut risen) = (Vec3::ZERO, Vec3::ZERO);
        for tri in indices.chunks_exact(3) {
            let at = |i: u32| Vec3::from(positions[i as usize]) - min;
            let [a, b, c] = [at(tri[0]), at(tri[1]), at(tri[2])];
            let facing = (b - a).cross(c - a) * 0.5;
            net += facing;
            risen += facing * (a + b + c) / 3.0;
        }
        let axis = net.abs().max_position();
        let area = net[axis];
        if area == 0.0 {
            return None;
        }
        let depth = (max - min)[axis];
        let mean = (risen[axis] / area).clamp(0.0, depth);
        let air = if area > 0.0 { depth - mean } else { mean };
        Some(Self { axis, area, air })
    }

    pub fn is_ground(&self, seen: Vec3, min: Vec3, max: Vec3) -> bool {
        self.area.abs() >= seen.element_sum() * OPEN && self.air > (max - min)[self.axis] * FILLED
    }

    /// Square metres a box around it would fill, as in [`Part::seen`].
    pub fn air_from_the_side(&self) -> f32 {
        self.air * self.area.abs().sqrt()
    }

    pub fn stands_for(&self, whole: &Self) -> bool {
        self.axis == whole.axis
            && (self.area / whole.area - 1.0).abs() <= 1.0 - OUTLINE
            && (self.air - whole.air).abs() <= whole.air * 0.5
    }
}

/// `part`, if it is ground, in `triangles` or as few more as keep its outline and its height.
pub(super) fn fewer(positions: &[[f32; 3]], part: &Part, triangles: usize) -> Option<Part> {
    let Shape::Mesh(indices) = &part.shape else {
        return None;
    };
    let whole = part.surface.filter(|_| part.ground)?;
    let mut count = triangles.max(2);
    while count < part.triangles() {
        let made = Part::of_mesh(positions, simplified(positions, indices, count));
        let stands = made.surface.is_some_and(|s| s.stands_for(&whole));
        if stands && made.triangles() < part.triangles() {
            return Some(Part {
                pinned: part.pinned,
                lost: part.lost,
                ..made
            });
        }
        count *= 2;
    }
    None
}

/// `simplify` reads the whole buffer it is given.
pub(super) fn simplified(positions: &[[f32; 3]], indices: &[u32], triangles: usize) -> Vec<u32> {
    let mut own: Vec<u32> = Vec::new();
    let mut place: Map<u32, u32> = Map::default();
    let local: Vec<u32> = (indices.iter())
        .map(|&i| {
            *place.entry(i).or_insert_with(|| {
                own.push(i);
                own.len() as u32 - 1
            })
        })
        .collect();
    let corners: Vec<[f32; 3]> = own.iter().map(|&i| positions[i as usize]).collect();
    let out = simplify(&corners, &local, triangles);
    out.into_iter().map(|i| own[i as usize]).collect()
}
