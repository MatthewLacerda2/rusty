//! A point's blend sees through a thin wall, so no far side's probe may be the nearer.

use glam::{IVec3, Mat3, Vec3};

use super::super::fit::{each, sees};
use super::super::spaces::Spaces;
use super::super::Layout;
use super::cubes::{Lattice, WALL};
use super::stand::Kept;
use super::PROBE_CLEARANCE;
use crate::lightmap::{Rays, Tri};

/// Metres off a wall's face.
const LIFT: f32 = 0.01;
/// Of the clearance, between places tried.
const STEP: f32 = 0.5;
const STEPS: i32 = 8;
/// Two walls this alike in direction are one.
const ALIKE: f32 = 0.7;
/// One added may lead on the first side in its turn. A Dust2-sized level settles in 7.
const ROUNDS: usize = 8;

struct Across {
    probe: Vec3,
    /// On the other face, `far` from the first probe.
    face: Vec3,
    far: f32,
}

/// A wall by one of `by` gets one past it, where none is so near.
pub(super) fn pair(
    layout: &Layout,
    (spaces, lit): (&Spaces, &[bool]),
    mut by: Vec<Vec3>,
    (lattice, clear): (Lattice, f32),
    kept: &mut Kept,
) {
    let rays = &layout.rays;
    let steps = steps();
    for _ in 0..ROUNDS {
        let before = &*kept;
        let found = each(&by, |_, &probe| {
            let mut out = Vec::new();
            for (way, off) in walls(rays, probe, lattice.fine) {
                let clear = clear.min(off);
                let (y, z) = way.any_orthonormal_pair();
                let turned = Mat3::from_cols(way, y, z);
                for far in crossed(rays, probe, way, off + lattice.fine) {
                    let face = probe + way * far;
                    if before.lights(face, far) {
                        continue;
                    }
                    let places = steps.iter().map(|&s| turned * s * (clear * STEP));
                    let near = places.take_while(|by| by.length() <= far);
                    let at = clearest(layout, (spaces, lit), (face, clear), near);
                    out.extend(at.map(|probe| Across { probe, face, far }));
                }
            }
            out
        });
        by.clear();
        for one in found.into_iter().flatten() {
            if !kept.lights(one.face, one.far) {
                kept.keep(one.probe, Some(lattice.fine));
                by.push(one.probe);
            }
        }
    }
}

/// The first with room, else the least.
fn clearest(
    layout: &Layout,
    (spaces, lit): (&Spaces, &[bool]),
    (face, clear): (Vec3, f32),
    places: impl Iterator<Item = Vec3>,
) -> Option<Vec3> {
    let rays = &layout.rays;
    let mut tight = None;
    for at in places.map(|by| face + by) {
        if !spaces.at(at).is_some_and(|s| lit[s]) {
            continue;
        }
        let off = rays.nearest_within(at, clear, |t| t.seen).map(|h| h.t);
        let room = off.is_none();
        if !(room || tight.is_none() && off >= Some(PROBE_CLEARANCE)) || !sees(rays, face, at) {
            continue;
        }
        if room {
            return Some(at);
        }
        tight = Some(at);
    }
    tight
}

/// Nearest first, x off the face.
fn steps() -> Vec<Vec3> {
    let along = || -STEPS..=STEPS;
    let mut out: Vec<IVec3> = (0..=STEPS)
        .flat_map(|x| along().flat_map(move |y| along().map(move |z| IVec3::new(x, y, z))))
        .collect();
    out.sort_by_key(|v| v.length_squared());
    out.into_iter().map(|v| v.as_vec3()).collect()
}

/// Past each surface: the wall may stand behind a crate.
fn crossed(rays: &Rays, at: Vec3, way: Vec3, reach: f32) -> Vec<f32> {
    let mut out = Vec::new();
    let mut from = 0.0;
    while let Some(hit) = rays.closest(at, way, from, reach) {
        from = hit.t + LIFT;
        out.push(from);
    }
    out
}

fn walls(rays: &Rays, at: Vec3, reach: f32) -> Vec<(Vec3, f32)> {
    let ahead = |t: &Tri| {
        let normal = t.normal().normalize_or_zero();
        normal * (t.a - at).dot(normal).signum()
    };
    let mut out: Vec<(Vec3, f32)> = Vec::new();
    while let Some(hit) = rays.nearest_within(at, reach, |t| {
        let way = ahead(t);
        let known = out.iter().any(|(w, _)| w.dot(way) > ALIKE);
        t.seen && way != Vec3::ZERO && way.y.abs() < WALL && !known
    }) {
        out.push((ahead(&rays.tris[hit.tri]), hit.t));
    }
    out
}
