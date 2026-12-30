use glam::Vec3;

use super::{each, sees, sequence};
use crate::lightmap::Rays;
use crate::placement::occupancy::{Occupancy, OpenAir, Solid, CELL};
use crate::placement::{EYE_HEIGHT, VERTICAL_HEADROOM};

/// Surface points, held between these: a city costs a bounded time.
const PER_SQUARE_METRE: f64 = 1.0;
const LEAST: f64 = 512.0;
pub(super) const MOST: usize = 8192;
/// Metres off the surface.
const OFF: f32 = 0.05;
/// Metres of air a crouched actor needs.
const BODY: f32 = 1.0;
/// Metres.
const FEET: f32 = 0.3;
/// Metres kept from a column's ends.
const MARGIN: f32 = 0.1;
const FLOOR: f32 = 0.7;
/// Axis rays that meet a back.
const BURIED: usize = 3;
/// A larger level's cells are coarser.
const FILL_CELLS: usize = 32_000_000;

#[derive(Clone, Copy, Debug)]
pub(super) struct Point {
    pub at: Vec3,
    /// `None` in the air.
    pub normal: Option<Vec3>,
}

#[derive(Clone, Copy)]
struct Open {
    at: Vec3,
    normal: Vec3,
    /// Metres of air over a floor.
    column: Option<f32>,
    /// Play starts here: a floor under a ceiling, or its column's lowest.
    start: bool,
}

pub(super) fn sample(rays: &Rays, two_sided: &[bool]) -> Vec<Point> {
    let spots = spread(rays, two_sided);
    let top = (rays.tris.iter().filter(|t| t.seen))
        .flat_map(|t| [t.a.y, t.a.y + t.e1.y, t.a.y + t.e2.y])
        .filter(|y| y.is_finite())
        .fold(f32::MIN, f32::max)
        + VERTICAL_HEADROOM;
    let level = Level {
        rays,
        two_sided,
        top,
    };
    let open: Vec<Option<Open>> = each(&spots, |_, &(at, normal)| level.open(at, normal));
    let Some(grid) = Occupancy::build_capped(&solids(rays), CELL, FILL_CELLS) else {
        return Vec::new();
    };
    let starts = (open.iter().flatten()).filter(|o| o.start);
    let air = OpenAir::fill(grid, starts.map(|o| (o.at, o.normal)));
    let mut points = Vec::new();
    for (k, o) in open.iter().enumerate() {
        let Some(o) = o.filter(|o| air.is_over(o.at, o.normal)) else {
            continue;
        };
        points.push(Point {
            at: o.at,
            normal: Some(o.normal),
        });
        if let Some(column) = o.column.filter(|&c| c >= BODY) {
            let eye = EYE_HEIGHT.min(column - MARGIN);
            let camera = MARGIN + sequence::share(k) * (column - 2.0 * MARGIN);
            points.extend([eye, camera].map(|up| Point {
                at: o.at + Vec3::Y * up,
                normal: None,
            }));
        }
    }
    points
}

/// Points an equal area apart.
fn spread(rays: &Rays, two_sided: &[bool]) -> Vec<(Vec3, Vec3)> {
    let (mut ends, mut total) = (Vec::new(), 0.0f64);
    for (i, t) in rays.tris.iter().enumerate() {
        let area = f64::from(t.normal().length()) * 0.5;
        if t.seen && area.is_finite() && area > 0.0 {
            total += area;
            ends.push((total, i));
        }
    }
    if ends.is_empty() {
        return Vec::new();
    }
    let count = (total * PER_SQUARE_METRE).clamp(LEAST, MOST as f64) as usize;
    let spot = |k: usize| {
        let want = (k as f64 + 0.5) / count as f64 * total;
        let i = ends[ends.partition_point(|e| e.0 < want).min(ends.len() - 1)].1;
        let (t, (u, v)) = (&rays.tris[i], sequence::in_triangle(k));
        let turned = two_sided[i] && k % 2 == 1;
        let normal = t.normal().normalize_or_zero() * if turned { -1.0 } else { 1.0 };
        (t.a + t.e1 * u + t.e2 * v + normal * OFF, normal)
    };
    (0..count).map(spot).collect()
}

fn solids(rays: &Rays) -> Vec<Solid> {
    let mut out: Vec<(u32, Solid)> = Vec::new();
    for t in rays.tris.iter().filter(|t| t.seen) {
        if out.last().is_none_or(|(mesh, _)| *mesh != t.mesh) {
            let none = Solid {
                vertices: Vec::new(),
                triangles: Vec::new(),
                convex: false,
            };
            out.push((t.mesh, none));
        }
        let Some((_, solid)) = out.last_mut() else {
            continue;
        };
        let first = solid.vertices.len() as u32;
        solid.vertices.extend([t.a, t.a + t.e1, t.a + t.e2]);
        solid.triangles.push([first, first + 1, first + 2]);
    }
    out.into_iter().map(|(_, s)| s).collect()
}

struct Level<'a> {
    rays: &'a Rays,
    two_sided: &'a [bool],
    top: f32,
}

impl Level<'_> {
    /// `None` inside a solid, under the ground and past the level's edge: straight down from
    /// open air there is a floor.
    fn open(&self, at: Vec3, normal: Vec3) -> Option<Open> {
        let axes = [
            Vec3::Y,
            Vec3::X,
            Vec3::NEG_X,
            Vec3::Z,
            Vec3::NEG_Z,
            Vec3::NEG_Y,
        ];
        let hits = axes.map(|d| self.look(at, d));
        let backs = hits.iter().filter(|h| h.is_some_and(|h| h.1)).count();
        if backs >= BURIED || hits[5].is_none_or(|(_, back)| back) {
            return None;
        }
        let column = (normal.y >= FLOOR).then(|| hits[0].map_or(self.top - at.y, |h| h.0));
        let covered = hits[0].is_some();
        Some(Open {
            at,
            normal,
            column,
            start: column.is_some_and(|c| c >= BODY)
                && self.stands(at)
                && (covered || !self.floor_under(at)),
        })
    }

    fn look(&self, from: Vec3, dir: Vec3) -> Option<(f32, bool)> {
        let hit = self.rays.closest(from, dir, 0.0, f32::MAX)?;
        let back = self.rays.tris[hit.tri].normal().dot(dir) > 0.0;
        Some((hit.t, back && !self.two_sided[hit.tri]))
    }

    /// A floor's sliver past its wall holds nobody.
    fn stands(&self, at: Vec3) -> bool {
        let body = at + Vec3::Y * BODY * 0.5;
        (0..8).all(|k| {
            let (sin, cos) = (k as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
            let foot = body + Vec3::new(cos, 0.0, sin) * FEET;
            let floor = self.look(foot, Vec3::NEG_Y);
            sees(self.rays, body, foot) && floor.is_some_and(|(t, back)| t <= BODY && !back)
        })
    }

    fn floor_under(&self, at: Vec3) -> bool {
        let range = (OFF * 2.0, f32::MAX);
        let floor = |t: &crate::lightmap::Tri| t.seen && t.normal().y > 0.0;
        (self.rays)
            .closest_of(at, Vec3::NEG_Y, range, floor)
            .is_some()
    }
}
