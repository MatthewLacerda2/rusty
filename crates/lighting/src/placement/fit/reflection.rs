use glam::Vec3;

use crate::lightmap::Rays;

use super::{boxes, projects, sequence, FitScene, Reach, Spread};
use rusty_scene::lighting::reflection_probe::ProbeFrame;
use rusty_scene::{ReflectionProbe, ReflectionProbeSet};

/// Reflected rays a point is judged by.
const RAYS: usize = 4;
/// Metres: no error counts for more, and one where only one of the two rays meets the sky
/// counts for this much.
pub const WORST_ERROR: f32 = 50.0;
/// Metres a point may stand past a volume it is still inside of: a wall's own face.
const AT_THE_FACE: f32 = 0.1;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReflectionFit {
    pub reach: Reach,
    /// Over the points reached.
    pub error: Option<Spread>,
    /// How far the projected boxes' faces pass the walls they meet.
    pub through_walls: Option<Spread>,
}

impl FitScene {
    pub fn reflections(&self, set: &ReflectionProbeSet) -> ReflectionFit {
        let probes = &set.probes;
        let frames: Vec<_> = probes.iter().map(ReflectionProbe::frame).collect();
        let prepared = set.prepared();
        let judged = self.judge(|i, p| {
            let inside = |f| ProbeFrame::distance_sq(f, p.at) <= AT_THE_FACE.powi(2);
            if !frames.iter().any(inside) {
                return None;
            }
            let blend = prepared.blend(p.at)?;
            let second = blend.second.map(|s| (s, blend.second_weight));
            let drawn = [Some((blend.first, blend.first_weight)), second];
            Some(std::array::from_fn::<f32, RAYS, _>(|k| {
                let dir = sequence::direction(i * RAYS + k, p.normal);
                let (mut sum, mut all) = (0.0, 0.0);
                for (probe, weight) in drawn.into_iter().flatten() {
                    sum += weight * reflection_error(&self.rays, &probes[probe], p.at, dir);
                    all += weight;
                }
                sum / all
            }))
        });
        let errors = judged.iter().flatten().flatten().copied().collect();
        ReflectionFit {
            reach: self.reach(|i| judged[i].is_some()),
            error: Spread::of(errors),
            through_walls: Spread::of(boxes::through_walls(&self.rays, probes)),
        }
    }
}

/// Metres between what `dir` meets from the point and what the probe's cube shows for it.
pub(in crate::placement) fn reflection_error(
    rays: &Rays,
    probe: &ReflectionProbe,
    at: Vec3,
    dir: Vec3,
) -> f32 {
    let shown = match projects(probe) {
        true => probe.parallax_correct(at, dir),
        false => dir,
    };
    let land = |from: Vec3, d: Vec3| {
        let hit = rays.closest(from, d, 0.0, f32::MAX)?;
        Some(from + d * hit.t)
    };
    let off = match (land(at, dir), land(probe.position, shown)) {
        (Some(truth), Some(seen)) => truth.distance(seen),
        // The sky has no distance: how far apart the two looks at it are, at the worst's.
        (None, None) => dir.distance(shown) * WORST_ERROR,
        _ => WORST_ERROR,
    };
    off.min(WORST_ERROR)
}
