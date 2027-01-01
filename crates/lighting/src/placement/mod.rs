mod fit;
mod grid;
mod light;
mod liquid;
mod occupancy;
mod rank;
mod reflection;
pub mod spaces;
#[doc(hidden)]
pub mod test_level;
mod walls;

pub use self::fit::{FitScene, LightFit, Reach, ReflectionFit, Spread};
pub use self::grid::static_scene_aabb;
use self::grid::{is_own, own_box};
pub use self::light::{plan_light_probes, PROBE_CLEARANCE};
pub use self::liquid::{liquids, Liquid};
pub use self::occupancy::Solid;
pub use self::reflection::{
    plan_reflection_probes, ReflectionPlacement, ReflectionPlan, OPEN_AIR_IMPORTANCE,
};
use self::spaces::Spaces;
pub use self::walls::{Met, Walls};
use crate::lightmap::{Rays, Tri};
use glam::Vec2;
use rusty_scene::lighting::floor::FloorGrid;
use rusty_scene::Scene;

/// Metres: a standing actor's eyes.
pub const EYE_HEIGHT: f32 = 1.6;

/// Metres over a floor an actor's head and hands move through.
pub const VERTICAL_HEADROOM: f32 = 3.0;

/// Where actors go.
pub struct Floors {
    /// Where they stand, clear of liquids.
    pub grid: FloorGrid,
    /// The floors under a liquid, waded: no probe is placed by them, the ranks count them.
    waded: Vec<(Vec2, f32, f32)>,
    /// Told by a navmesh: what holds none, no actor reaches.
    pub walked: bool,
}

/// Over the navmesh's floor, else over the static colliders.
pub fn survey(scene: &Scene, floor: Option<FloorGrid>, floor_cell: f32) -> Option<Floors> {
    let walked = floor.is_some();
    let mut grid = floor.or_else(|| FloorGrid::from_static(scene, floor_cell))?;
    let waded = liquid::drown(&mut grid, &liquid::liquids(scene));
    Some(Floors {
        grid,
        waded,
        walked,
    })
}

/// What the probes are placed in, found once a bake.
pub struct Layout {
    /// The level's rooms, streets and open air; `None` with nothing solid.
    pub spaces: Option<Spaces>,
    rays: Rays,
    /// The colliders that say where actors are.
    actors: Vec<Solid>,
}

impl Layout {
    pub fn of(solids: &[Solid]) -> Self {
        Self {
            spaces: Spaces::find(solids, spaces::CELL),
            rays: Rays::build(triangles(solids)),
            actors: light::actors(solids),
        }
    }
}

fn triangles(solids: &[Solid]) -> Vec<Tri> {
    let of = |(k, s): (usize, &Solid)| {
        let corner = |&i: &u32| s.vertices.get(i as usize).copied();
        let sound = |[a, b, c]: &[u32; 3]| {
            let at = [corner(a)?, corner(b)?, corner(c)?];
            at.iter().all(|v| v.is_finite()).then_some(at)
        };
        (s.triangles.iter().enumerate())
            .filter_map(|(i, t)| sound(t).map(|at| (i, at)))
            .map(|(i, [a, b, c])| Tri::new(a, b, c, k as u32, i as u32 * 3))
            .collect::<Vec<_>>()
    };
    solids.iter().enumerate().flat_map(of).collect()
}

#[cfg(test)]
#[path = "../placement_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "limits_tests.rs"]
mod limits_tests;

#[cfg(test)]
#[path = "liquid_tests.rs"]
mod liquid_tests;
#[doc(hidden)]
pub mod six_levels;
#[doc(hidden)]
pub mod test_sites;
