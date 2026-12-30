use glam::{IVec3, Vec3};

use super::super::fit::{each, sees};
use super::super::spaces::Spaces;
use super::super::Layout;
use super::cubes::FINEST;
use super::{across, Cube, Lattice, PROBE_CLEARANCE};
use crate::lightmap::Rays;
use rusty_core::collections::Map;

/// Of the mean of two cubes' sides: a probe nearer another that sees it adds little.
const APART: f32 = 0.8;

/// Places tried along a cube.
const ACROSS: f32 = 32.0;
/// Of the finest side, where there is room: nearer a thin wall, a probe lights its far side.
const CLEAR: f32 = 0.3;

pub(super) struct Kept<'a> {
    rays: &'a Rays,
    all: Vec<Vec3>,
    manual: usize,
    side: f32,
    /// Each with its cube's side; a manual one takes its neighbour's.
    near: Map<IVec3, Vec<(Vec3, Option<f32>)>>,
}

impl<'a> Kept<'a> {
    pub fn of(rays: &'a Rays, manual: &[Vec3], side: f32) -> Self {
        let mut kept = Self {
            rays,
            all: Vec::new(),
            manual: 0,
            side,
            near: Map::default(),
        };
        let sound = manual.iter().filter(|m| m.is_finite());
        sound.for_each(|&m| kept.keep(m, None));
        kept.manual = kept.all.len();
        kept
    }

    fn cube(&self, at: Vec3) -> IVec3 {
        (at / self.side).floor().as_ivec3()
    }

    pub fn keep(&mut self, at: Vec3, side: Option<f32>) {
        self.near.entry(self.cube(at)).or_default().push((at, side));
        self.all.push(at);
    }

    /// Unless one stands too near, with nothing between.
    fn offer(&mut self, at: Vec3, side: f32) -> bool {
        let apart = |of: Option<f32>| (side + of.unwrap_or(side)) * 0.5 * APART;
        let mut near = self.near(at);
        let crowds = near.any(|&(p, of)| p.distance(at) < apart(of) && sees(self.rays, at, p));
        drop(near);
        if !crowds {
            self.keep(at, Some(side));
        }
        !crowds
    }

    pub fn lights(&self, at: Vec3, far: f32) -> bool {
        let mut near = self.near(at);
        near.any(|&(p, _)| p.distance(at) <= far && sees(self.rays, at, p))
    }

    fn near(&self, at: Vec3) -> impl Iterator<Item = &(Vec3, Option<f32>)> {
        let middle = self.cube(at);
        let around = (0..27).map(move |k| middle + IVec3::new(k % 3, k / 3 % 3, k / 9) - 1);
        around.filter_map(|c| self.near.get(&c)).flatten()
    }

    /// By place.
    pub fn placed(mut self) -> Vec<Vec3> {
        let mut placed = self.all.split_off(self.manual);
        placed.sort_by(|a, b| {
            let by = |axis: usize| a[axis].total_cmp(&b[axis]);
            by(2).then(by(1)).then(by(0))
        });
        placed
    }
}

/// One probe a cube, at the clear place of its space nearest its middle.
pub(super) fn stand(
    layout: &Layout,
    (spaces, lit): (&Spaces, &[bool]),
    cubes: &[Cube],
    lattice: Lattice,
    kept: &mut Kept,
) {
    let around: Vec<Vec<Vec3>> = (0..3)
        .map(|size| steps(lattice.side(size), spaces.cell()))
        .collect();
    let roomy = (lattice.fine * CLEAR).max(PROBE_CLEARANCE);
    let found = each(cubes, |_, cube| {
        let middle = lattice.middle(cube.at, cube.size);
        let mut near = None;
        for &by in &around[cube.size as usize] {
            let at = middle + by;
            if spaces.at(at) != Some(cube.space) {
                continue;
            }
            let Some(hit) = layout.rays.nearest_within(at, roomy, |t| t.seen) else {
                return Some(at);
            };
            if hit.t >= PROBE_CLEARANCE {
                near = near.or(Some(at));
            }
        }
        near
    });
    let mut found: Vec<(Vec3, &Cube)> = (found.into_iter().zip(cubes))
        .filter_map(|(at, cube)| Some((at?, cube)))
        .collect();
    // One pushed to its cube's edge stands by a neighbour's, so last.
    let pushed = |at: Vec3, cube: &Cube| {
        at.distance(lattice.middle(cube.at, cube.size)) / lattice.side(cube.size)
    };
    found.sort_by(|a, b| {
        let by = |(at, cube): &(Vec3, &Cube)| (cube.room, pushed(*at, cube));
        let (a, b) = (by(a), by(b));
        a.0.cmp(&b.0).then(a.1.total_cmp(&b.1))
    });
    let mut fine = Vec::new();
    for (at, cube) in found {
        if kept.offer(at, lattice.side(cube.room)) && cube.size == FINEST {
            fine.push(at);
        }
    }
    across::pair(layout, (spaces, lit), &fine, (lattice, roomy), kept);
}

/// From a cube's middle to places all over it, nearest first.
fn steps(side: f32, cell: f32) -> Vec<Vec3> {
    let cell = cell.max(side / ACROSS);
    let n = (side * 0.5 / cell).ceil() as i32 - 1;
    let along = || -n..=n;
    let mut out: Vec<IVec3> = along()
        .flat_map(|z| along().flat_map(move |y| along().map(move |x| IVec3::new(x, y, z))))
        .collect();
    out.sort_by_key(|v| v.length_squared());
    out.into_iter().map(|v| v.as_vec3() * cell).collect()
}
