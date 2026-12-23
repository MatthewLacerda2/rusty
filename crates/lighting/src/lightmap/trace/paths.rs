use std::f32::consts::{PI, TAU};

use glam::{Vec3, Vec4};

use super::super::rng::Rng;
use super::emitter::Emitter;
use super::sources::Picks;
use super::{clamp_indirect, TexelLight, Tracer, SURFACE_OFFSET, T_MIN};
use rusty_scene::lighting::sh::Sh9;

#[derive(Clone, Copy, Debug, Default)]
pub(in crate::lightmap) struct Paths {
    pub sum: Vec3,
    pub dir: Vec3,
}

#[derive(Clone, Copy, Debug)]
pub(in crate::lightmap) struct Shown {
    pub direct: Vec3,
    pub direct_dir: Vec3,
    /// Not a `Vec4`: one is held per texel between passes, and its alignment would grow
    /// `Shown` from 40 bytes to 48.
    pub mask: [f32; 4],
}

impl Paths {
    pub fn light(&self, done: u32, shown: &Shown) -> TexelLight {
        let n = done.max(1) as f32;
        TexelLight {
            indirect: self.sum / n,
            direct: shown.direct,
            indirect_dir: self.dir / n,
            direct_dir: shown.direct_dir,
            mask: Vec4::from_array(shown.mask),
            valid: true,
        }
    }
}

impl Tracer<'_> {
    pub(in crate::lightmap) fn texel(
        &self,
        position: Vec3,
        normal: Vec3,
        (samples, direct): (u32, u32),
        bounces: u32,
        rng: &mut Rng,
    ) -> TexelLight {
        let mut paths = Paths::default();
        self.gather(position, normal, (samples, bounces), rng, &mut paths);
        self.resolve(position, normal, (samples, direct), &paths, rng)
    }

    pub(in crate::lightmap) fn gather(
        &self,
        position: Vec3,
        normal: Vec3,
        (count, bounces): (u32, u32),
        rng: &mut Rng,
        paths: &mut Paths,
    ) {
        let origin = position + normal * SURFACE_OFFSET;
        let mut picks = Picks::default();
        for _ in 0..count {
            let (radiance, dir) = self.path(origin, normal, bounces, rng, &mut picks);
            paths.sum += radiance;
            paths.dir += dir;
        }
    }

    pub(in crate::lightmap) fn resolve(
        &self,
        position: Vec3,
        normal: Vec3,
        (samples, direct): (u32, u32),
        paths: &Paths,
        rng: &mut Rng,
    ) -> TexelLight {
        let shown = self.shown(position, normal, direct, rng);
        paths.light(samples, &shown)
    }

    pub(in crate::lightmap) fn shown(
        &self,
        position: Vec3,
        normal: Vec3,
        area_samples: u32,
        rng: &mut Rng,
    ) -> Shown {
        let origin = position + normal * SURFACE_OFFSET;
        let (direct, direct_dir) = self.direct(origin, normal, area_samples, rng);
        Shown {
            direct: direct / PI,
            direct_dir: direct_dir / PI,
            mask: self.mask(origin).to_array(),
        }
    }

    /// A light probe's radiance, all but the lamps' direct light.
    pub(in crate::lightmap) fn probe(
        &self,
        position: Vec3,
        (rays, bounces): (u32, u32),
        rng: &mut Rng,
    ) -> Sh9 {
        let (mut sh, mut picks) = (Sh9::zero(), Picks::default());
        let lamps = self.emitters_around(position);
        let rays = rays.max(1);
        let turn = (rng.next_f32(), rng.next_f32());
        let mut add = |dir: Vec3, radiance: Vec3, weight: f32| {
            // One bad material or lamp loses its rays, never the whole probe.
            if radiance.is_finite() {
                sh.add_sample(dir, radiance, weight / rays as f32);
            }
        };
        for i in 0..rays {
            if let Some((dir, seen)) = self.emitter_seen(position, &lamps, rng) {
                add(dir, seen, 1.0);
            }
            let dir = sphere_point(i, rays, turn);
            let seen = self.seen((position, dir), bounces.max(1), &lamps, rng, &mut picks);
            add(dir, seen, 1.0 / SPHERE_PDF);
        }
        sh
    }

    /// Every emitter, however far: a probe's few rays would else find a small one by luck.
    fn emitters_around(&self, point: Vec3) -> Around {
        let mut total = 0.0;
        let weigh = |e: &Emitter| {
            let w = f64::from(e.weight_around(point));
            total += if w.is_finite() { w } else { 0.0 };
            total
        };
        Around {
            upto: self.sources.emitters.iter().map(weigh).collect(),
        }
    }

    fn emitter_seen(&self, point: Vec3, lamps: &Around, rng: &mut Rng) -> Option<(Vec3, Vec3)> {
        let k = lamps.pick(rng)?;
        let emitter = &self.sources.emitters[k];
        let u = [rng.next_f32(), rng.next_f32(), rng.next_f32()];
        let (dir, d, cos_emit, radiance) = emitter.aim(point, u)?;
        let share = self.rays.seen_past(point, dir, (T_MIN, d));
        let pdf = lamps.chance(k) * emitter.pdf(d, cos_emit) + SPHERE_PDF;
        (share != Vec3::ZERO).then(|| (dir, radiance * share / pdf))
    }

    fn seen(
        &self,
        (point, dir): (Vec3, Vec3),
        bounces: u32,
        lamps: &Around,
        rng: &mut Rng,
        picks: &mut Picks,
    ) -> Vec3 {
        let hit = self.rays.closest(point, dir, T_MIN, f32::MAX);
        let crossed = self.crossed(point, dir, &hit, SPHERE_PDF, |k| lamps.chance(k));
        let crossed = crossed.unwrap_or(Vec3::ZERO);
        let share = self.share(point, dir, &hit);
        let Some(hit) = hit else {
            return crossed + self.sky(dir) * share;
        };
        let Some((at, normal, albedo)) = self.surface(&hit, dir) else {
            return crossed;
        };
        let glow = self.glow(&hit, point, dir, SPHERE_PDF, |k| lamps.chance(k));
        let lit = self.next_event(at, normal, (true, bounces > 1), rng, picks);
        let (further, _) = self.walk((at, normal, albedo), 1..bounces, rng, picks);
        crossed + glow * share + clamp_indirect((albedo * lit.0 / PI + further) * share)
    }
}

/// The emitters' pick weights at one point, summed up to each.
struct Around {
    upto: Vec<f64>,
}

impl Around {
    fn total(&self) -> f64 {
        self.upto.last().copied().unwrap_or(0.0)
    }

    fn pick(&self, rng: &mut Rng) -> Option<usize> {
        let at = f64::from(rng.next_f32()) * self.total();
        Some(self.upto.partition_point(|&u| u <= at)).filter(|&k| k < self.upto.len())
    }

    fn chance(&self, k: usize) -> f32 {
        let before = k.checked_sub(1).map_or(0.0, |j| self.upto[j]);
        match self.total() > 0.0 {
            true => ((self.upto[k] - before) / self.total()) as f32,
            false => 0.0,
        }
    }
}

const SPHERE_PDF: f32 = 1.0 / (2.0 * TAU);

/// A golden-angle spiral; `turn`, in 0..1, moves all `n` points, so their mean over it is exact.
fn sphere_point(i: u32, n: u32, turn: (f32, f32)) -> Vec3 {
    const GOLDEN: f64 = 0.618_033_988_749_894_9;
    let y = 1.0 - 2.0 * (i as f32 + turn.0) / n as f32;
    let phi = TAU * ((f64::from(i) * GOLDEN).fract() as f32 + turn.1);
    let r = (1.0 - y * y).max(0.0).sqrt();
    Vec3::new(r * phi.cos(), y, r * phi.sin())
}
