use glam::{Vec2, Vec3, Vec3Swizzles};

use super::capture::CLEAR;
use crate::lightmap::Rays;
use crate::placement::liquid::{self, liquids, Liquid};
use crate::placement::spaces::Spaces;
use crate::placement::{static_scene_aabb, EYE_HEIGHT};
use rusty_scene::lighting::floor::FloorGrid;
use rusty_scene::Scene;

/// Points a space is fitted by.
const SAMPLES: usize = 1024;
/// The golden ratio's: the points form no lattice.
const GOLDEN: f64 = 0.618_033_988_749_894_9;
/// Metres.
const STEP: f32 = 0.5;
/// Metres.
const ABOUT: f32 = 4.0;

pub(super) struct Level<'a> {
    pub spaces: &'a Spaces,
    pub rays: &'a Rays,
    /// The level's highest point.
    pub top: f32,
    floor: Option<&'a FloorGrid>,
    /// The active scene's box, with another loaded beside it.
    pub own: Option<(Vec3, Vec3)>,
    liquids: Vec<Liquid>,
    samples: Vec<Vec<Vec3>>,
    /// By space, each middle and width.
    doors: Vec<Vec<(Vec3, f32)>>,
}

#[derive(Clone, Copy)]
pub(super) struct Met {
    pub at: Vec3,
    pub normal: Vec3,
    pub t: f32,
    /// Of the space it was met from.
    pub own: bool,
}

impl<'a> Level<'a> {
    pub fn of(
        scene: &Scene,
        (spaces, rays): (&'a Spaces, &'a Rays),
        floor: Option<&'a FloorGrid>,
    ) -> Self {
        let mut doors = vec![Vec::new(); spaces.spaces.len()];
        let walled = |s: usize| !spaces.spaces[s].open;
        for o in (spaces.openings.iter()).filter(|o| o.spaces.iter().all(|&s| walled(s))) {
            for s in o.spaces {
                doors[s].push((o.middle, o.width));
            }
        }
        let tops = (rays.tris.iter()).flat_map(|t| [t.a, t.a + t.e1, t.a + t.e2]);
        Self {
            spaces,
            rays,
            top: tops.map(|v| v.y).fold(f32::MIN, f32::max),
            floor,
            own: (scene.loaded.several())
                .then(|| static_scene_aabb(scene))
                .flatten(),
            liquids: liquids(scene),
            samples: samples(spaces),
            doors,
        }
    }

    /// A loaded neighbour plans its own.
    pub fn ours(&self, space: usize) -> bool {
        let at = self.spaces.spaces[space].widest;
        (self.own).is_none_or(|(lo, hi)| at.cmpge(lo - ABOUT).all() && at.cmple(hi + ABOUT).all())
    }

    pub fn samples(&self, space: usize) -> &[Vec3] {
        &self.samples[space]
    }

    pub fn doors(&self, space: usize) -> &[(Vec3, f32)] {
        &self.doors[space]
    }

    pub fn look(&self, space: usize, from: Vec3, dir: Vec3) -> Option<Met> {
        let hit = self.rays.closest(from, dir, 0.0, f32::MAX)?;
        let normal = self.rays.tris[hit.tri].normal().normalize_or_zero();
        let normal = if normal.dot(dir) > 0.0 {
            -normal
        } else {
            normal
        };
        let at = from + dir * hit.t;
        // A wall takes its own cell and may brush the next.
        let own = [1.0, 1.75].into_iter().any(|cells: f32| {
            self.spaces.at(at + normal * (cells * self.spaces.cell())) == Some(space)
        });
        let t = hit.t;
        Some(Met { at, normal, t, own })
    }

    pub fn sees(&self, from: Vec3, to: Vec3) -> bool {
        crate::placement::fit::sees(self.rays, from, to)
    }

    pub fn clear(&self, at: Vec3) -> f32 {
        self.rays.nearest(at, |t| t.seen).map_or(f32::MAX, |h| h.t)
    }

    /// Clear of liquids, as of solids.
    pub fn dry(&self, at: Vec3) -> bool {
        let wet = |l: &Liquid| {
            let on = at.xz().cmpge(l.min).all() && at.xz().cmple(l.max).all();
            // A pool on the roof wets no room under it.
            on && at.y < l.surface + CLEAR && self.sees(at, at.with_y(l.surface))
        };
        !self.liquids.iter().any(wet)
    }

    /// Of an actor standing under a point.
    pub fn eyes(&self, at: Vec3) -> Option<Vec3> {
        let grid = self.floor?;
        let cell = ((at.xz() - grid.origin) / grid.cell).round();
        let size = Vec2::new(grid.width as f32, grid.depth as f32);
        if cell.cmplt(Vec2::ZERO).any() || cell.cmpge(size).any() {
            return None;
        }
        let cell = cell.y as usize * grid.width + cell.x as usize;
        let floor = liquid::floors_of(grid, cell)
            .filter(|&f| f <= at.y + STEP)
            .reduce(f32::max)?;
        Some(Vec3::new(at.x, floor + EYE_HEIGHT, at.z))
    }
}

/// Of each space, some cells, the same whatever stands elsewhere.
fn samples(spaces: &Spaces) -> Vec<Vec<Vec3>> {
    let cell = spaces.cell().powi(3);
    let strides: Vec<usize> = (spaces.spaces.iter())
        .map(|s| ((s.volume / cell) as usize).div_ceil(SAMPLES).max(1))
        .collect();
    let mut met = vec![0usize; strides.len()];
    let mut out = vec![Vec::new(); strides.len()];
    for (at, s) in spaces.cells() {
        let (stride, k) = (strides[s], met[s]);
        met[s] += 1;
        let pick = ((k / stride) as f64 * GOLDEN).fract() * stride as f64;
        if k % stride == pick as usize {
            out[s].push(at);
        }
    }
    out
}
