//! What a renderer is asked to draw, a material slot at a time.

use glam::{Vec2, Vec3};

use super::super::input::BakeMesh;
use super::sample_count;

/// Samples a world unit, as many as a lightmap's default texels.
const DENSITY: f32 = 8.0;
/// Samples along the edge of the largest triangle.
pub(super) const MAX_SIDE: u32 = 256;
/// A scene's samples, past which each triangle takes fewer: 32 MB.
pub(super) const BUDGET: u64 = 4 << 20;

#[derive(Clone, Copy, Debug)]
pub struct Corner {
    pub position: Vec3,
    pub normal: Vec3,
    pub uv: Vec2,
    pub color: [u8; 4],
}

/// One slot's triangles, to be drawn with `entity`'s material there.
#[derive(Clone, Debug)]
pub struct Sheet {
    pub entity: u32,
    pub slot: usize,
    pub corners: Vec<[Corner; 3]>,
    /// Per triangle, its samples along an edge, never 0.
    pub sides: Vec<u32>,
}

impl Sheet {
    pub(super) fn of(mesh: &BakeMesh, range: std::ops::Range<u32>, slot: usize) -> Self {
        let corner = |&i: &u32| {
            let i = i as usize;
            Corner {
                position: mesh.positions[i],
                normal: mesh.normals[i],
                uv: mesh.uvs.get(i).copied().unwrap_or_default(),
                color: mesh.color_at(i),
            }
        };
        let triangles = mesh.indices[range.start as usize..range.end as usize].chunks_exact(3);
        let corners: Vec<[Corner; 3]> = triangles
            .map(|t| [corner(&t[0]), corner(&t[1]), corner(&t[2])])
            .collect();
        Self {
            entity: mesh.entity,
            slot,
            sides: corners.iter().map(side).collect(),
            corners,
        }
    }

    pub fn sample_count(&self) -> usize {
        self.sides.iter().map(|&s| sample_count(s) as usize).sum()
    }
}

fn side([a, b, c]: &[Corner; 3]) -> u32 {
    let (a, b, c) = (a.position, b.position, c.position);
    let longest = a.distance(b).max(b.distance(c)).max(c.distance(a));
    ((longest * DENSITY).ceil() as u32).clamp(1, MAX_SIDE)
}

/// Fewer samples a triangle where all of them would pass `budget`; never none.
pub(super) fn fit(sheets: &mut [Sheet], budget: u64) {
    let asked: u64 = sheets.iter().map(|s| s.sample_count() as u64).sum();
    if asked <= budget {
        return;
    }
    let share = (budget as f64 / asked as f64).sqrt();
    for side in sheets.iter_mut().flat_map(|s| &mut s.sides) {
        *side = ((f64::from(*side) * share) as u32).max(1);
    }
}
