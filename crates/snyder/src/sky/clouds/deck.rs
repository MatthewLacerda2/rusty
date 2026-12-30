use glam::Vec3;

use super::field::{Field, Noises};
use super::kind::Kind;
use super::walk::{Ray, Walk};

const EARTH_KM: f32 = 6360.0;

/// Three quarters of what a droplet, which scatters mostly forward, turns back.
const TURNED_BACK: f32 = 0.12;

/// Light after many bounces, approximated: it fades as one over the depth, not as its
/// exponential, so a thick cloud is grey underneath and never black.
pub fn diffused(depth: f32) -> f32 {
    1.0 / (1.0 + TURNED_BACK * depth)
}

pub struct Deck<'a> {
    pub field: Field<'a>,
    pub base: f32,
    step: f32,
}

/// Shares.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Marched {
    pub left: f32,
    /// Bounced once, before the phase.
    pub once: f32,
    pub often: f32,
    pub above: f32,
    pub below: f32,
    /// How far through the shell, 0 to 1.
    pub along: f32,
}

impl Marched {
    fn settled(self, [near, far]: [f32; 2]) -> Self {
        let hidden = (1.0 - self.left).max(1e-9);
        let along = (self.along / hidden - near) / (far - near).max(1e-9);
        let (left, more) = match self.left < OPAQUE {
            true => (0.0, 1.0 / hidden),
            false => (self.left, 1.0),
        };
        Self {
            left,
            once: self.once * more,
            often: self.often * more,
            above: self.above * more,
            below: self.below * more,
            along: along.clamp(0.0, 1.0),
        }
    }
}

const OPAQUE: f32 = 0.006;
/// A step that shows less is as lit as the one before it.
const FAINT: f32 = 0.02;
/// Over the shell's thickness.
const LIGHT_STEPS: [f32; 4] = [0.04, 0.12, 0.26, 0.54];

impl<'a> Deck<'a> {
    pub fn new(
        kind: &'a Kind,
        noises: &'a Noises,
        (darkness, seed): (f64, u64),
        steps: f32,
    ) -> Self {
        let field = Field::new(kind, noises, darkness as f32, seed);
        Self {
            base: kind.base,
            step: field.thick / steps,
            field,
        }
    }

    pub fn top(&self) -> f32 {
        self.base + self.field.thick
    }

    /// At the same heights whatever the view, or a thin cloud shows rungs.
    #[inline(always)]
    pub fn step(&self, ray: &Ray, distance: f32) -> f32 {
        let up = ray.view.y.max(0.6);
        (self.step / up).max(distance * 0.004)
    }

    #[inline(always)]
    pub fn at(&self, ray: &Ray, distance: f32) -> Vec3 {
        let drop = distance * distance * ray.level.length_squared() / (2.0 * EARTH_KM);
        let height = distance * ray.view.y + drop;
        let y = (height - self.base) / self.field.thick;
        Vec3::new(ray.view.x * distance, y, ray.view.z * distance)
    }

    pub fn depth(&self, ray: &Ray) -> f32 {
        let [mut at, end] = ray.span;
        let mut depth = 0.0;
        while at < end {
            let step = self.step(ray, at) * 1.5;
            let point = self.at(ray, at + step / 2.0);
            if let Some(hill) = self.field.hills(point) {
                depth += self.field.density(point, hill, true) * step;
            }
            at += step;
        }
        depth * self.field.extinction
    }

    /// `light` is as the cloud sees it.
    pub fn march(&self, ray: &Ray, light: Vec3) -> Marched {
        let mut seen = Marched {
            left: 1.0,
            ..Marched::default()
        };
        let whole = self.field.extinction * self.field.thick;
        let mut last = None;
        for step in Walk::new(self, ray) {
            let kept = (-step.density * self.field.extinction * step.length).exp();
            let share = seen.left * (1.0 - kept);
            seen.left *= kept;
            let sunward = match last.filter(|_| share < FAINT) {
                Some(depth) => depth,
                None => self.sunward(step.point, light),
            };
            last = Some(sunward);
            let y = step.point.y;
            seen.once += share * (-sunward).exp();
            seen.often += share * diffused(sunward);
            seen.above += share * diffused(whole * (step.hill.top - y).max(0.0));
            seen.below += share * diffused(whole * y);
            seen.along += share * step.distance;
            if seen.left < OPAQUE {
                break;
            }
        }
        seen.settled(ray.span)
    }

    #[inline(always)]
    fn sunward(&self, from: Vec3, light: Vec3) -> f32 {
        let toward = Vec3::new(
            light.x * self.field.thick,
            light.y,
            light.z * self.field.thick,
        );
        let (mut gone, mut depth) = (0.0, 0.0);
        for length in LIGHT_STEPS {
            let point = from + toward * (gone + length / 2.0);
            if let Some(hill) = self.field.hills(point) {
                depth += self.field.density(point, hill, length < 0.05) * length;
            }
            gone += length;
        }
        depth * self.field.thick * self.field.extinction
    }
}
