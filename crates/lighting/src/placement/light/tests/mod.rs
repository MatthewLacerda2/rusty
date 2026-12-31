use glam::{IVec3, Vec3};

use super::super::fit::sees;
use super::super::spaces::Spaces;
use super::super::test_level::{block, boxes};
use super::super::{survey, triangles, Layout, Solid};
use super::cubes::{share, Cube, Lattice};
use super::{actors, lit, plan_light_probes, stood_in, PROBE_CLEARANCE};
use crate::lightmap::Rays;
use rusty_scene::Scene;

mod across;
mod far;
mod places;
mod reach;
mod sources;
mod spacing;

const SPACING: f32 = 4.0;

struct Placed {
    layout: Layout,
    probes: Vec<Vec3>,
}

fn place(scene: &Scene) -> Placed {
    place_by(scene, &[])
}

fn place_by(scene: &Scene, manual: &[Vec3]) -> Placed {
    let layout = layout(scene);
    let floor = survey(scene, None, 0.5);
    let probes = plan_light_probes(scene, &layout, floor.as_ref(), SPACING, manual);
    Placed { layout, probes }
}

/// The spaces of a coarser grid than a bake's: a quarter the time.
fn layout(scene: &Scene) -> Layout {
    let solids = boxes(scene);
    Layout {
        spaces: Spaces::find(&solids, 0.5),
        rays: Rays::build(triangles(&solids)),
        actors: actors(&solids),
    }
}

impl Placed {
    /// Metres to the nearest probe that sees a place.
    fn nearest(&self, at: Vec3) -> f32 {
        let seen = self.probes.iter().filter(|&&p| self.sees(at, p));
        seen.map(|p| p.distance(at)).fold(f32::MAX, f32::min)
    }

    fn sees(&self, a: Vec3, b: Vec3) -> bool {
        sees(&self.layout.rays, a, b)
    }

    fn within(&self, lo: [f32; 3], hi: [f32; 3]) -> usize {
        let (lo, hi) = (Vec3::from(lo), Vec3::from(hi));
        let on = |p: &&Vec3| p.cmpge(lo).all() && p.cmple(hi).all();
        self.probes.iter().filter(on).count()
    }
}

fn add(scene: &mut Scene, lo: [f32; 3], hi: [f32; 3]) {
    block(scene, Vec3::from(lo), Vec3::from(hi));
}

/// Closed walls, floor and ceiling round the air from the origin to `size`.
fn hall(scene: &mut Scene, [x, y, z]: [f32; 3], wall: f32) {
    let w = wall;
    add(scene, [-w, -w, -w], [x + w, 0.0, z + w]);
    add(scene, [-w, y, -w], [x + w, y + w, z + w]);
    add(scene, [-w, 0.0, -w], [0.0, y, z + w]);
    add(scene, [x, 0.0, -w], [x + w, y, z + w]);
    add(scene, [0.0, 0.0, -w], [x, y, 0.0]);
    add(scene, [0.0, 0.0, z], [x, y, z + w]);
}
