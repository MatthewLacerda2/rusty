mod fit;
mod grid;
mod light;
mod liquid;
mod occupancy;
mod reflection;
pub mod spaces;
#[doc(hidden)]
pub mod test_level;

use glam::Vec3;

pub use self::fit::{FitScene, LightFit, Reach, ReflectionFit, Spread};
pub use self::grid::{plan_light_probes, static_scene_aabb, ProbeGridPlan};
pub use self::liquid::{liquids, Liquid};
pub use self::occupancy::{Occupancy, Solid};
pub use self::reflection::{
    plan_reflection_probes, ReflectionPlacement, ReflectionPlan, OPEN_AIR_IMPORTANCE,
};
use self::spaces::Spaces;
use crate::lightmap::{Rays, Tri};
use rusty_scene::lighting::floor::FloorGrid;
use rusty_scene::Scene;

/// Metres: a standing actor's eyes.
pub const EYE_HEIGHT: f32 = 1.6;

/// World units over the bounds, so probes cover an actor's head, not only the floor.
pub const VERTICAL_HEADROOM: f32 = 3.0;

pub struct Site {
    pub floor: FloorGrid,
    pub occupancy: Occupancy,
}

impl Site {
    pub fn survey(
        scene: &Scene,
        floor: Option<FloorGrid>,
        solids: Option<&[Solid]>,
        floor_cell: f32,
    ) -> Option<Self> {
        let occupancy = match solids {
            Some(solids) => Occupancy::build(solids, occupancy::CELL),
            None => Occupancy::from_static_boxes(scene, occupancy::CELL),
        }?;
        let mut floor = floor.or_else(|| FloorGrid::from_static(scene, floor_cell))?;
        liquid::drown(&mut floor, &liquid::liquids(scene));
        Some(Self { floor, occupancy })
    }

    pub fn plan_light_probes(&self, spacing: f32, manual: &[Vec3]) -> Vec<Vec3> {
        light::plan_light_set(&self.floor, &self.occupancy, spacing, manual)
    }
}

/// What the reflection probes are fitted to, found once a bake.
pub struct Layout {
    /// The level's rooms, streets and open air; `None` with nothing solid.
    pub spaces: Option<Spaces>,
    rays: Rays,
}

impl Layout {
    pub fn of(solids: &[Solid]) -> Self {
        Self {
            spaces: Spaces::find(solids, spaces::CELL),
            rays: Rays::build(triangles(solids)),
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
#[path = "light_tests.rs"]
mod light_tests;
#[cfg(test)]
#[path = "liquid_tests.rs"]
mod liquid_tests;
#[doc(hidden)]
pub mod six_levels;
#[doc(hidden)]
pub mod test_sites;
