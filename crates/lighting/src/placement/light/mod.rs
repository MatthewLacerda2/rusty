//! Light probes through the level's spaces, by cubes finer near walls and where actors stand.

mod cubes;
mod stand;

use glam::{IVec3, Vec3};

use self::cubes::{Cube, Lattice};
use self::stand::Kept;
use super::spaces::Spaces;
use super::{is_own, own_box, Floors, Layout, VERTICAL_HEADROOM};
use rusty_core::collections::Set;
use rusty_scene::lighting::floor::FloorGrid;
use rusty_scene::Scene;

/// Metres a probe keeps from geometry.
pub const PROBE_CLEARANCE: f32 = 0.3;

/// Metres: finer than the spaces' grid tells, and wider than most rooms.
const SPACING: [f32; 2] = [1.0, 16.0];

/// Probes `spacing` apart where actors stand, half that by the walls there, twice it far from
/// both.
pub fn plan_light_probes(
    scene: &Scene,
    layout: &Layout,
    floor: Option<&Floors>,
    spacing: f32,
    manual: &[Vec3],
) -> Vec<Vec3> {
    let Some(spaces) = &layout.spaces else {
        return Vec::new();
    };
    let lattice = Lattice::of(spacing.max(SPACING[0]).min(SPACING[1]) * 0.5);
    let stood = floor.map(|f| stood_in(&f.grid, lattice));
    let own = own_box(scene);
    let walked = stood.as_ref().filter(|_| floor.is_some_and(|f| f.walked));
    let mut lit = lit(spaces, (walked, lattice));
    for (lit, space) in lit.iter_mut().zip(&spaces.spaces) {
        *lit &= is_own(own, space.widest);
    }
    let mut air = spaces.cubes(lattice.origin, lattice.fine);
    air.retain(|&(_, s)| lit[s]);
    let cubes = cubes::share(layout, spaces, &air, (stood.as_ref(), lattice));
    let mut kept = Kept::of(&layout.rays, manual, lattice.side(2));
    stand::stand(layout, spaces, &cubes, lattice, &mut kept);
    kept.placed()
}

/// The finest cubes whose middles an actor may be at.
fn stood_in(floor: &FloorGrid, lattice: Lattice) -> Set<IVec3> {
    let mut out = Set::default();
    let floors = (floor.cells.iter().enumerate())
        .filter_map(|(i, c)| c.map(|c| (i, c.floor, c.ceiling)))
        .chain(floor.upper.iter().map(|&(i, y)| (i, y, f32::INFINITY)));
    // The floor plan stops short of walls.
    let reach = floor.cell * 0.5 + floor.inset;
    for (i, y, ceiling) in floors {
        let at = floor.centre(i % floor.width, i / floor.width);
        let top = ceiling.min(y + VERTICAL_HEADROOM);
        let (lo, hi) = (
            Vec3::new(at.x - reach, y, at.y - reach),
            Vec3::new(at.x + reach, top, at.y + reach),
        );
        let cube = |at: Vec3| (at - lattice.origin) / lattice.fine - 0.5;
        let first = cube(lo).ceil().as_ivec3();
        let last = cube(hi).floor().as_ivec3();
        for z in first.z..=last.z {
            for y in first.y..=last.y.max(first.y) {
                out.extend((first.x..=last.x).map(|x| IVec3::new(x, y, z)));
            }
        }
    }
    out
}

/// By space: a hollow no opening joins to the open air or to an actor is sealed. With no
/// navmesh to tell, none is.
fn lit(spaces: &Spaces, (walked, lattice): (Option<&Set<IVec3>>, Lattice)) -> Vec<bool> {
    let Some(walked) = walked else {
        return vec![true; spaces.spaces.len()];
    };
    let mut lit: Vec<bool> = spaces.spaces.iter().map(|s| s.open).collect();
    for &cube in walked.iter() {
        if let Some(s) = spaces.at(lattice.middle(cube, 0)) {
            lit[s] = true;
        }
    }
    let mut look: Vec<usize> = (0..lit.len()).filter(|&s| lit[s]).collect();
    let mut beside = vec![Vec::new(); lit.len()];
    for [a, b] in spaces.openings.iter().map(|o| o.spaces) {
        beside[a].push(b);
        beside[b].push(a);
    }
    while let Some(s) = look.pop() {
        for &next in &beside[s] {
            if !std::mem::replace(&mut lit[next], true) {
                look.push(next);
            }
        }
    }
    lit
}

#[cfg(test)]
mod tests;
