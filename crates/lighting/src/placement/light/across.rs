//! A point's blend sees through a thin wall, so no far side's probe may be the nearer.

use glam::Vec3;

use super::super::fit::{each, sees};
use super::super::spaces::Spaces;
use super::super::Layout;
use super::cubes::{Lattice, WALL};
use super::stand::Kept;
use crate::lightmap::{Rays, Tri};

/// Metres off a wall's face.
const LIFT: f32 = 0.01;
/// Of a cell, between the places tried past a wall.
const STEP: f32 = 0.25;
/// Two walls this alike in direction are one.
const ALIKE: f32 = 0.7;

struct Across {
    probe: Vec3,
    /// On the wall's other face.
    face: Vec3,
    /// How far the first probe is from it.
    far: f32,
}

/// A wall by a probe of `by` gets one past it, where none there is as near.
pub(super) fn pair(
    layout: &Layout,
    (spaces, lit): (&Spaces, &[bool]),
    by: &[Vec3],
    (lattice, clear): (Lattice, f32),
    kept: &mut Kept,
) {
    let rays = &layout.rays;
    let found = each(by, |_, &probe| {
        let walls = walls(rays, probe, lattice.fine).into_iter();
        let past = |(way, off): (Vec3, f32)| {
            let clear = clear.min(off);
            let step = spaces.cell() * STEP;
            let steps = 1..=((lattice.fine + clear) / step).ceil() as i32;
            let mut places = steps.map(|k| probe + way * (off + k as f32 * step));
            let other = places.find(|&at| {
                spaces.at(at).is_some_and(|s| lit[s])
                    && rays.nearest_within(at, clear, |t| t.seen).is_none()
                    && !sees(rays, probe, at)
            })?;
            let back = rays.nearest_within(other, lattice.fine, |t| {
                t.seen && ahead(t, other).dot(-way) > ALIKE
            })?;
            let face = other - way * (back.t - LIFT);
            let far = probe.distance(face);
            Some(Across {
                probe: other,
                face,
                far,
            })
        };
        walls.filter_map(past).collect::<Vec<_>>()
    });
    for one in found.into_iter().flatten() {
        if !kept.lights(one.face, one.far) {
            kept.keep(one.probe, Some(lattice.fine));
        }
    }
}

fn ahead(tri: &Tri, from: Vec3) -> Vec3 {
    let normal = tri.normal().normalize_or_zero();
    normal * (tri.a - from).dot(normal).signum()
}

/// The ways to the walls squarely before a place, and how far.
fn walls(rays: &Rays, at: Vec3, reach: f32) -> Vec<(Vec3, f32)> {
    let mut seen: Vec<Vec3> = Vec::new();
    let mut out = Vec::new();
    while let Some(hit) = rays.nearest_within(at, reach, |t| {
        let way = ahead(t, at);
        t.seen
            && way != Vec3::ZERO
            && way.y.abs() < WALL
            && !seen.iter().any(|s| s.dot(way) > ALIKE)
    }) {
        let tri = &rays.tris[hit.tri];
        let way = ahead(tri, at);
        seen.push(way);
        // Else it is past the wall's end.
        let off = (tri.a - at).dot(way);
        if off > hit.t * WALL {
            out.push((way, off));
        }
    }
    out
}
