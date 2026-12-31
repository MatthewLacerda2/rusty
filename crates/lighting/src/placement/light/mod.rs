//! Light probes through the level's spaces, by cubes finer near walls and where actors stand.

mod across;
mod cubes;
mod stand;
mod thin;

use glam::{IVec3, Vec3};

use self::cubes::{Cube, Lattice};
use self::stand::Kept;
pub(super) use self::thin::actors;
use self::thin::thin;
use super::rank::{self, floors};
use super::spaces::Spaces;
use super::{is_own, own_box, Floors, Layout, VERTICAL_HEADROOM};
use rusty_core::collections::Set;
use rusty_scene::lighting::floor::FloorGrid;
use rusty_scene::Scene;

/// Metres a probe keeps from geometry.
pub const PROBE_CLEARANCE: f32 = 0.3;

/// Metres: finer than the spaces' grid tells, and wider than most rooms.
const SPACING: [f32; 2] = [1.0, 16.0];

/// `spacing` apart where actors go, half by walls there, twice elsewhere, doubling far off.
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
    let spacing = match spacing.is_nan() {
        true => SPACING[0],
        false => spacing.clamp(SPACING[0], SPACING[1]),
    };
    let lattice = Lattice::of(spacing * 0.5);
    let stood = floor.map(|f| stood_in(&f.grid, spaces, lattice));
    let own = own_box(scene);
    let walked = stood.as_ref().filter(|_| floor.is_some_and(|f| f.walked));
    let mut lit = lit(spaces, walked);
    for (lit, space) in lit.iter_mut().zip(&spaces.spaces) {
        *lit &= is_own(own, space.widest);
    }
    let mut air = spaces.cubes(lattice.origin, lattice.fine);
    air.retain(|&(_, s)| lit[s]);
    let ranks = rank::of(spaces, &layout.rays, floor);
    let actors = actors_at(scene);
    let trod = walked.filter(|_| !actors.is_empty()).into_iter().flatten();
    let waded = floor.filter(|f| f.walked && !actors.is_empty());
    let waded = waded.into_iter().flat_map(|f| &f.waded);
    let mut points = manual.to_vec();
    points.extend(waded.map(|&(at, y, _)| Vec3::new(at.x, y, at.y)));
    points.extend(&actors);
    let said = (trod.map(|&(at, _)| at), &layout.actors[..], &points[..]);
    thin(&mut air, spaces, said, lattice);
    let cubes = cubes::share(layout, spaces, &air, (stood.as_ref(), lattice), &ranks);
    let mut kept = Kept::of(&layout.rays, manual, lattice.side(2));
    stand::stand(layout, (spaces, &lit), &cubes, lattice, &mut kept);
    kept.placed()
}

/// Where agents and characters are: loads bake a navmesh with none.
fn actors_at(scene: &Scene) -> Vec<Vec3> {
    let world = &scene.world;
    let ids = world.ids_with_nav_agent().into_iter();
    let ids = ids.chain(world.ids_with_character_controller());
    ids.map(|id| world.world_position(id)).collect()
}

/// The finest cubes an actor is in, with his space.
type Stood = Set<(IVec3, usize)>;

fn stood_in(floor: &FloorGrid, spaces: &Spaces, lattice: Lattice) -> Stood {
    let mut out = Stood::default();
    // The floor plan stops short of walls.
    let reach = floor.cell * 0.5 + floor.inset;
    let mut missed = Vec::new();
    for (at, y, ceiling) in floors(floor) {
        let top = ceiling.min(y + VERTICAL_HEADROOM);
        let Some(space) = spaces.at(Vec3::new(at.x, y.midpoint(top), at.y)) else {
            continue;
        };
        let cube = |by: f32, y: f32| {
            let at = Vec3::new(at.x + by, y, at.y + by);
            (at - lattice.origin) / lattice.fine - 0.5
        };
        let first = cube(-reach, y).ceil().as_ivec3();
        let last = cube(reach, top).floor().as_ivec3();
        if first.cmpgt(last).any() {
            // Else his fullest cube.
            let up = match first.y > last.y {
                true => cube(0.0, y.midpoint(top)).y.round() as i32,
                false => first.y,
            };
            missed.push((cube(0.0, y).round().as_ivec3().with_y(up), space));
        }
        for z in first.z..=last.z {
            for y in first.y..=last.y {
                out.extend((first.x..=last.x).map(|x| (IVec3::new(x, y, z), space)));
            }
        }
    }
    // A floor between two rows of middles.
    let beside = [IVec3::ZERO, IVec3::X, IVec3::NEG_X, IVec3::Z, IVec3::NEG_Z];
    missed.retain(|&(own, s)| !beside.iter().any(|&by| out.contains(&(own + by, s))));
    out.extend(missed);
    out
}

/// By space: a hollow joined to no open air or actor is sealed.
fn lit(spaces: &Spaces, walked: Option<&Stood>) -> Vec<bool> {
    let Some(walked) = walked else {
        return vec![true; spaces.spaces.len()];
    };
    let mut lit: Vec<bool> = spaces.spaces.iter().map(|s| s.open).collect();
    walked.iter().for_each(|&(_, s)| lit[s] = true);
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
