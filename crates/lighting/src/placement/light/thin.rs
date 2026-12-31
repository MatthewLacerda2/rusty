//! Open air far from actors: probe spacing doubles with distance.

use glam::{IVec3, Vec3};

use super::super::occupancy::{spans, Occupancy, Solid};
use super::super::spaces::Spaces;
use super::cubes::{Lattice, COARSEST};
use rusty_core::collections::{Map, Set};

/// Square metres. A wider collider is the ground, and would make all of it near.
const GROUND: f32 = 65_536.0;
/// Doublings past the coarsest cube: 32 km.
const MOST: u32 = 12;
/// Most cells to grid colliders in.
const CELLS: usize = 1 << 26;

/// The colliders that say where actors are.
pub(in crate::placement) fn actors(solids: &[Solid]) -> Vec<Solid> {
    let ground = |s: &&Solid| {
        let Some((lo, hi)) = s.bounds() else {
            return false;
        };
        let at = |i: u32| s.vertices.get(i as usize).copied();
        let under = |t: &[u32; 3]| {
            let [a, b, c] = [at(t[0])?, at(t[1])?, at(t[2])?];
            Some((b - a).cross(c - a).y.abs() * 0.5)
        };
        let surface: f32 = s.triangles.iter().filter_map(under).sum();
        // Closed, so covered twice.
        let covered = |surface: f32| surface * if closed(s) { 0.5 } else { 1.0 };
        let footprint = (hi.x - lo.x) * (hi.z - lo.z);
        footprint > GROUND && surface > GROUND && covered(surface) > GROUND
    };
    let actors = solids.iter().filter(|s| s.collider && !ground(s));
    actors.cloned().collect()
}

/// Every edge, by its ends, is shared evenly.
fn closed(solid: &Solid) -> bool {
    let at = |i: u32| {
        let corner = solid.vertices.get(i as usize);
        corner.map(|v| v.to_array().map(f32::to_bits))
    };
    let mut open = Set::default();
    for &[a, b, c] in &solid.triangles {
        for (from, to) in [(a, b), (b, c), (c, a)] {
            let mut edge = [at(from), at(to)];
            edge.sort_unstable();
            if !open.insert(edge) {
                open.remove(&edge);
            }
        }
    }
    open.is_empty()
}

/// A far cube's nearest air so far: its order, and the fine cube.
type Nearest = ((f32, i32, i32, i32), IVec3);

/// By place: a plain is one space.
pub(super) fn thin(
    air: &mut Vec<(IVec3, usize)>,
    spaces: &Spaces,
    (floor, actors, points): (impl Iterator<Item = IVec3>, &[Solid], &[Vec3]),
    lattice: Lattice,
) {
    let coarse = |p: Vec3| {
        ((p - lattice.origin) / lattice.side(COARSEST))
            .floor()
            .as_ivec3()
    };
    let mut sources: Set<IVec3> = floor.map(|at| at >> COARSEST as i32).collect();
    sources.extend((points.iter().filter(|p| p.is_finite())).map(|&p| coarse(p)));
    solid_cells(actors, lattice.side(COARSEST) * 0.5, |p| {
        sources.insert(coarse(p));
    });
    if sources.is_empty() {
        return;
    }
    let near = near(&sources);
    let level = |at: IVec3| {
        (1..=MOST)
            .take_while(|&k| !near[k as usize - 1].contains(&(at >> k as i32)))
            .last()
    };
    // Nearest the middle, lowest first.
    let mut one: Map<(IVec3, u32, usize), Nearest> = Map::default();
    let mut told: Map<IVec3, Option<u32>> = Map::default();
    air.retain(|&(at, space)| {
        let in_coarse = at >> COARSEST as i32;
        let told = || *told.entry(in_coarse).or_insert_with(|| level(in_coarse));
        let Some(k) = spaces.spaces[space].open.then(told).flatten() else {
            return true;
        };
        let cube = in_coarse >> k as i32;
        let side = lattice.side(COARSEST + k);
        let middle = lattice.origin + (cube.as_vec3() + 0.5) * side;
        let off = lattice.middle(at, 0) - middle;
        let rank = (off.x * off.x + off.z * off.z, at.y, at.z, at.x);
        let best = one.entry((cube, k, space)).or_insert((rank, at));
        if rank < best.0 {
            *best = (rank, at);
        }
        false
    });
    let mut far: Vec<(IVec3, usize)> = (one.into_iter())
        .map(|((_, _, space), (_, at))| (at, space))
        .collect();
    far.sort_unstable_by_key(|&(at, s)| (s, at.z, at.y, at.x));
    air.append(&mut far);
}

/// Per doubling, the cubes by a source.
fn near(sources: &Set<IVec3>) -> Vec<Set<IVec3>> {
    (1..=MOST)
        .map(|k| {
            let held: Set<IVec3> = sources.iter().map(|&s| s >> k as i32).collect();
            let around = |c: IVec3| {
                (0..27).map(move |i| c + IVec3::new(i % 3, i / 3 % 3, i / 9) - IVec3::ONE)
            };
            held.iter().flat_map(|&c| around(c)).collect()
        })
        .collect()
}

/// The middle of each cell a solid takes.
fn solid_cells(solids: &[Solid], cell: f32, mut take: impl FnMut(Vec3)) {
    let fits = |d: [usize; 3]| d.iter().fold(1usize, |n, &d| n.saturating_mul(d)) <= CELLS;
    let Some(grid) = Occupancy::frame(solids, cell, fits) else {
        return;
    };
    for solid in solids {
        spans(&grid, solid, |x, z, (y0, y1)| {
            for y in y0..=y1 {
                let at = Vec3::new(x as f32, y as f32, z as f32) + 0.5;
                take(grid.origin + at * grid.cell);
            }
        });
    }
}
