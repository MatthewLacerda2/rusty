use glam::{IVec3, Vec3};

use super::super::fit::each;
use super::super::rank::Rank;
use super::super::spaces::Spaces;
use super::super::Layout;
use super::Stood;
use rusty_core::collections::{Map, Set};

/// Doublings of half the spacing: by walls where actors stand, for light turns there in a step.
pub(super) const FINEST: u32 = 0;
/// Elsewhere actors stand, and by surfaces of a room or street they reach.
const NEAR: u32 = 1;
/// The rest: 8 m at the default, as far as a probe lights (`fit::light::LIGHT_REACH`).
pub(super) const COARSEST: u32 = 2;
/// Under it, a wall.
pub(super) const WALL: f32 = 0.7;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct Cube {
    pub size: u32,
    /// Its probe's, in doublings: a cube halved for its neighbour's sake holds fewer.
    pub room: u32,
    pub at: IVec3,
    pub space: usize,
}

#[derive(Clone, Copy)]
pub(super) struct Lattice {
    pub fine: f32,
    pub origin: Vec3,
}

impl Lattice {
    /// Finest middles on whole sides, where walls tend to stand.
    pub fn of(fine: f32) -> Self {
        let origin = Vec3::new(-0.5, 0.0, -0.5) * fine;
        Self { fine, origin }
    }

    pub fn side(&self, size: u32) -> f32 {
        self.fine * (1 << size) as f32
    }

    pub fn middle(&self, at: IVec3, size: u32) -> Vec3 {
        self.origin + (at.as_vec3() + 0.5) * self.side(size)
    }
}

/// A cube halves while a part wants smaller ones, or one a quarter its side touches.
pub(super) fn share(
    layout: &Layout,
    spaces: &Spaces,
    air: &[(IVec3, usize)],
    (stood, lattice): (Option<&Stood>, Lattice),
    ranks: &[Rank],
) -> Vec<Cube> {
    let sizes = wanted(layout, spaces, air, (stood, lattice), ranks);
    // By space too: a room's cubes halve none past its wall.
    let mut wants: [Map<(IVec3, usize), u32>; 2] = Default::default();
    for (&(at, space), size) in air.iter().zip(sizes.iter().copied()) {
        for (k, map) in wants.iter_mut().enumerate() {
            let least = map.entry((at >> (k as i32 + 1), space)).or_insert(COARSEST);
            *least = size.min(*least);
        }
    }
    let [near, coarse] = wants;
    let mut halved: Map<IVec3, Vec<usize>> = Map::default();
    for (&(at, space), _) in near.iter().filter(|(_, &size)| size == FINEST) {
        halved.entry(at).or_default().push(space);
    }
    let pairs = spaces.openings.iter().map(|o| o.spaces);
    let joined: Set<[usize; 2]> = pairs.flat_map(|[a, b]| [[a, b], [b, a]]).collect();
    let touches = |&(at, space): &(IVec3, usize)| {
        let around = (0..64).map(|k| (at << 1) + IVec3::new(k % 4, k / 4 % 4, k / 16) - 1);
        let mut by = around.filter_map(|c| halved.get(&c)).flatten();
        by.any(|&s| s == space || joined.contains(&[space, s]))
    };
    let whole: Set<(IVec3, usize)> = (coarse.iter())
        .filter(|(at, &size)| size == COARSEST && !touches(at))
        .map(|(&at, _)| at)
        .collect();
    let of = |(&(at, space), wants): (&(IVec3, usize), u32)| {
        let size = match () {
            _ if whole.contains(&(at >> COARSEST, space)) => COARSEST,
            _ if near.get(&(at >> NEAR, space)) == Some(&FINEST) => FINEST,
            _ => NEAR,
        };
        Cube {
            size,
            room: size.max(wants.min(NEAR)),
            at: at >> size,
            space,
        }
    };
    let mut cubes: Vec<Cube> = air.iter().zip(sizes).map(of).collect();
    cubes.sort_unstable_by_key(|c| (c.size, c.at.z, c.at.y, c.at.x, c.space, c.room));
    cubes.dedup_by_key(|c| (c.size, c.at, c.space));
    cubes
}

fn wanted(
    layout: &Layout,
    spaces: &Spaces,
    air: &[(IVec3, usize)],
    (stood, lattice): (Option<&Stood>, Lattice),
    ranks: &[Rank],
) -> Vec<u32> {
    let fine = lattice.fine;
    each(air, |_, &(at, space)| {
        let middle = lattice.middle(at, FINEST);
        let stood = stood.is_some_and(|s| s.contains(&(at, space)));
        let far = |wall: bool| {
            let meets = |n: Vec3| !wall || n.y.abs() < WALL * n.length();
            let hit = layout.rays.nearest(middle, |t| t.seen && meets(t.normal()));
            hit.map_or(f32::MAX, |h| h.t)
        };
        let walled = || ranks[space] == Rank::Reached && !spaces.spaces[space].open;
        match stood {
            true if far(true) <= fine => FINEST,
            true => NEAR,
            false if walled() && far(false) <= fine * 2.0 => NEAR,
            false => COARSEST,
        }
    })
}
