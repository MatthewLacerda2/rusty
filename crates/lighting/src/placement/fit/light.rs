use glam::{IVec3, Vec3};

use super::{sees, FitScene, Reach, Spread};
use rusty_core::collections::Map;
use rusty_scene::lighting::probe::ProbeVolume;

/// Metres: a probe farther off lights a point by another place's light. Twice the
/// placement's default spacing.
pub const LIGHT_REACH: f32 = 8.0;
/// The share of a point's blend that must come from probes that see it.
const SEEN_SHARE: f32 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LightFit {
    pub reach: Reach,
    /// To the nearest probe that sees the point, over the points reached.
    pub nearest: Option<Spread>,
}

impl FitScene {
    pub fn light(&self, volume: &ProbeVolume) -> LightFit {
        let near = Near::of(volume.probes().iter().map(|p| p.position));
        let judged = self.judge(|_, p| {
            let lights = |at: Vec3| at.distance(p.at) <= LIGHT_REACH && sees(&self.rays, p.at, at);
            let seen = volume.sample_share(p.at, |q| f32::from(u8::from(lights(q.position))))?;
            let nearest = || {
                let mut around = near.around(p.at);
                around.sort_by(|a, b| a.0.total_cmp(&b.0));
                around.into_iter().find(|&(_, at)| lights(at))
            };
            (seen >= SEEN_SHARE).then(nearest)?.map(|n| n.0)
        });
        LightFit {
            reach: self.reach(|i| judged[i].is_some()),
            nearest: Spread::of(judged.iter().flatten().copied().collect()),
        }
    }
}

/// The probes by cubes of `LIGHT_REACH`, so a point looks in the 27 around it.
struct Near(Map<IVec3, Vec<Vec3>>);

impl Near {
    fn of(probes: impl Iterator<Item = Vec3>) -> Self {
        let mut cubes: Map<IVec3, Vec<Vec3>> = Map::default();
        for at in probes.filter(|p| p.is_finite()) {
            cubes.entry(Self::cube(at)).or_default().push(at);
        }
        Self(cubes)
    }

    fn cube(at: Vec3) -> IVec3 {
        (at / LIGHT_REACH).floor().as_ivec3()
    }

    fn around(&self, at: Vec3) -> Vec<(f32, Vec3)> {
        let middle = Self::cube(at);
        (0..27)
            .map(|k| middle + IVec3::new(k % 3 - 1, k / 3 % 3 - 1, k / 9 - 1))
            .filter_map(|c| self.0.get(&c))
            .flatten()
            .map(|&p| (p.distance(at), p))
            .collect()
    }
}
