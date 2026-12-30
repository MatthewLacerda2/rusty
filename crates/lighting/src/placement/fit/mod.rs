//! How well a level's probes fit it, from the static scene and the probes alone: no picture,
//! no navmesh, no seed. Lower is better in every number.

mod boxes;
pub(super) mod closed;
mod light;
mod points;
mod reflection;
pub(super) mod sequence;

use glam::Vec3;

use self::points::Point;
use crate::lightmap::{run_pool, BakeProgress, BakeScene, MapReads, Rays, UnreadScene};
use rusty_scene::{ReflectionProbe, Scene};

pub(super) use self::boxes::through_face;
pub use self::light::LightFit;
pub(super) use self::reflection::reflection_error;
pub use self::reflection::ReflectionFit;

/// The level's traced geometry and the points its probes are judged at.
pub struct FitScene {
    rays: Rays,
    points: Vec<Point>,
}

/// Shares, 0 to 1, of the points no probe serves; `None` with no such points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reach {
    pub points: usize,
    pub unreached: Option<f32>,
    pub unreached_surfaces: Option<f32>,
    pub unreached_air: Option<f32>,
}

/// Metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spread {
    pub median: f32,
    pub p95: f32,
    pub worst: f32,
}

impl FitScene {
    pub fn of(scene: &Scene) -> Self {
        // No map is decoded: a mapped Cutout stands solid.
        let maps = MapReads::averages(&|_, _| None);
        let read = UnreadScene::for_probes(scene).read(maps, &BakeProgress::default());
        Self::traced(read.expect("nothing cancels it"))
    }

    fn traced(mut level: BakeScene) -> Self {
        level.meshes.sort_by_key(|m| m.entity);
        let rays = Rays::of(&level);
        let closed = each(&level.meshes, |_, m| {
            let drawn_both = m.runs.iter().any(|r| r.two_sided);
            drawn_both.then(|| closed::closed(m))
        });
        let sheets: Vec<bool> = (rays.tris.iter())
            .map(|t| {
                let solid = |c: &Vec<bool>| c[t.first as usize / 3];
                level.meshes[t.mesh as usize].run_at(t.first).two_sided
                    && !closed[t.mesh as usize].as_ref().is_some_and(solid)
            })
            .collect();
        let points = points::sample(&rays, &sheets);
        Self { rays, points }
    }

    fn judge<T: Send>(&self, f: impl Fn(usize, &Point) -> T + Sync) -> Vec<T> {
        each(&self.points, f)
    }

    fn reach(&self, served: impl Fn(usize) -> bool) -> Reach {
        let share = |counts: &dyn Fn(&Point) -> bool| {
            let of = || (0..self.points.len()).filter(|&i| counts(&self.points[i]));
            let missed = of().filter(|&i| !served(i)).count();
            (of().count() > 0).then(|| missed as f32 / of().count() as f32)
        };
        Reach {
            points: self.points.len(),
            unreached: share(&|_| true),
            unreached_surfaces: share(&|p| p.normal.is_some()),
            unreached_air: share(&|p| p.normal.is_none()),
        }
    }
}

impl Spread {
    /// By nearest rank.
    fn of(mut values: Vec<f32>) -> Option<Self> {
        values.sort_by(f32::total_cmp);
        let rank = |share: f32| ((values.len() as f32 * share).ceil() as usize).max(1) - 1;
        Some(Self {
            worst: *values.last()?,
            median: values[rank(0.5)],
            p95: values[rank(0.95)],
        })
    }
}

pub(super) fn each<P: Clone + Send + Sync, T: Send>(
    items: &[P],
    f: impl Fn(usize, &P) -> T + Sync,
) -> Vec<T> {
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let look = |_: usize, first: usize, batch: &[P]| {
        let at = |(k, p)| f(first + k, p);
        batch.iter().enumerate().map(at).collect()
    };
    let done = |_: usize, _: Vec<P>, all: Vec<T>| all;
    let progress = BakeProgress::default();
    let mut out = run_pool(vec![items.to_vec()], threads, &progress, look, done);
    (out.as_mut().and_then(Vec::pop)).expect("one list in, none cancelled")
}

/// Whether nothing drawn stands between two points.
pub(super) fn sees(rays: &Rays, from: Vec3, to: Vec3) -> bool {
    let way = to - from;
    let length = way.length();
    if length <= GAP {
        return true;
    }
    let range = (0.0, length - GAP);
    !rays.occluded_by(from, way / length, range, |i| rays.tris[i].seen)
}

/// As `ReflectionProbeUniform::of` sends it: the scene's fallback is drawn unprojected.
pub(super) fn projects(probe: &ReflectionProbe) -> bool {
    probe.box_projection && !probe.fallback
}

/// Metres.
const GAP: f32 = 1.0e-3;

#[cfg(test)]
#[path = "tests/mod.rs"]
mod tests;
