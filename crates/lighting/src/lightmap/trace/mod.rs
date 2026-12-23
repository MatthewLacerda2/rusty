//! A texel stores `E / π`, as ambient and SSIL's bounce do; the forward shader multiplies it
//! by albedo.

use std::f32::consts::{PI, TAU};
use std::ops::Range;

use glam::{Vec2, Vec3, Vec4};

#[cfg(feature = "dev")]
#[doc(hidden)]
pub mod bench;
mod check;
mod direct;
mod emitter;
#[cfg(test)]
mod emitter_tests;
mod glow;
#[cfg(test)]
mod glow_tests;
mod grid;
#[cfg(test)]
mod grid_tests;
#[doc(hidden)]
pub mod hook;
#[cfg(test)]
mod mis_tests;
mod own;
mod paths;
#[cfg(test)]
mod pick_tests;
mod sources;
mod table;
#[cfg(test)]
mod table_tests;
mod validity;

pub(super) use direct::arrival;
pub use grid::{GridFrame, GridItem};
pub(super) use paths::{Paths, Shown};
pub use table::{source_table, EmitTriRow, EmitterRow, SourceTable, NO_EMITTER};

use super::input::BakeScene;
use super::rays::Rays;
use super::rng::Rng;
use rusty_core::color::luminance;
use sources::{Picks, Source, Sources};

/// World units, against self-intersection.
const SURFACE_OFFSET: f32 = 1e-3;
/// World units.
pub(super) const T_MIN: f32 = 1e-4;
/// Cycles' *Clamp Indirect* default: a path is scaled down, hue kept, until its
/// brightest channel is at most this. The texel's own direct light is never clamped.
pub(super) const INDIRECT_CLAMP: f32 = 10.0;
/// Russian roulette survival's bounds: the low one stops firefly reweighting.
const ROULETTE: (f32, f32) = (0.05, 0.95);

#[derive(Clone, Copy, Debug)]
pub struct TexelLight {
    pub indirect: Vec3,
    pub direct: Vec3,
    pub indirect_dir: Vec3,
    pub direct_dir: Vec3,
    pub mask: Vec4,
    pub valid: bool,
}

impl TexelLight {
    pub const INSIDE: Self = Self {
        indirect: Vec3::ZERO,
        direct: Vec3::ZERO,
        indirect_dir: Vec3::ZERO,
        direct_dir: Vec3::ZERO,
        mask: Vec4::ONE,
        valid: false,
    };
}

pub(super) struct Tracer<'a> {
    pub scene: &'a BakeScene,
    pub rays: &'a Rays,
    sources: Sources,
    probe: bool,
}

impl<'a> Tracer<'a> {
    pub(super) fn new(scene: &'a BakeScene, rays: &'a Rays) -> Self {
        let sources = Sources::build(scene, &rays.tris);
        Self {
            scene,
            rays,
            sources,
            probe: true,
        }
    }

    #[cfg(test)]
    pub(super) fn without_probe(self) -> Self {
        Self {
            probe: false,
            ..self
        }
    }

    fn path(
        &self,
        origin: Vec3,
        normal: Vec3,
        bounces: u32,
        rng: &mut Rng,
        picks: &mut Picks,
    ) -> (Vec3, Vec3) {
        let (own, own_dir) = self.next_event(origin, normal, (false, true), rng, picks);
        let from = (origin, normal, Vec3::ONE);
        let (radiance, first) = self.walk(from, 0..bounces.max(1), rng, picks);
        let total = own / PI + radiance;
        let clamped = clamp_indirect(total);
        let scale = luminance(clamped) / luminance(total).max(f32::MIN_POSITIVE);
        let dir = (own_dir / PI + first * luminance(radiance)) * scale.min(1.0);
        (clamped, dir)
    }

    /// `picks` holds the start's own `next_event`.
    fn walk(
        &self,
        (mut origin, mut normal, mut throughput): (Vec3, Vec3, Vec3),
        depths: Range<u32>,
        rng: &mut Rng,
        picks: &mut Picks,
    ) -> (Vec3, Vec3) {
        let (mut radiance, mut first) = (Vec3::ZERO, Vec3::ZERO);
        for depth in depths.clone() {
            if depth >= 2 {
                let p = throughput.max_element().clamp(ROULETTE.0, ROULETTE.1);
                if rng.next_f32() >= p {
                    break;
                }
                throughput /= p;
            }
            let dir = cosine_sample(normal, rng);
            if depth == depths.start {
                first = dir;
            }
            let pdf = normal.dot(dir) / PI;
            let hit = self.rays.closest(origin, dir, T_MIN, f32::MAX);
            let share = self.share(origin, dir, &hit);
            let chance = |k| picks.chance(Source::Emitter(k));
            if let Some(crossed) = self.crossed(origin, dir, &hit, pdf, chance) {
                radiance += throughput * crossed;
            }
            throughput *= share;
            let Some(hit) = hit else {
                radiance += throughput * self.sky(dir);
                break;
            };
            let Some((point, hit_normal, albedo)) = self.surface(&hit, dir) else {
                break;
            };
            radiance += throughput * self.glow(&hit, origin, dir, pdf, chance);
            let more = depth + 1 < depths.end;
            let lit = self
                .next_event(point, hit_normal, (true, more), rng, picks)
                .0;
            radiance += throughput * albedo * lit / PI;
            throughput *= albedo;
            (origin, normal) = (point, hit_normal);
        }
        (radiance, first)
    }

    /// Visibility per light, not light: the shader multiplies the live attenuation by it, as
    /// Unity's shadowmask does.
    pub(super) fn mask(&self, point: Vec3) -> Vec4 {
        let mut mask = Vec4::ONE;
        for (i, light) in self.scene.lights.iter().enumerate() {
            let Some(c) = light.mask_channel else {
                continue;
            };
            if let Some((to_light, distance, _)) = arrival(light, point, Vec2::ZERO) {
                let share = (self.rays).reaching(i, point, to_light, (T_MIN, distance));
                if share != Vec3::ONE {
                    mask[c as usize] = mask[c as usize].min(luminance(share));
                }
            }
        }
        mask
    }

    fn sky(&self, dir: Vec3) -> Vec3 {
        // A trilight's `incoming` rings below zero toward the poles; unclamped it would
        // break `|indirect_dir| <= luminance(indirect)`.
        self.scene.sky.incoming(dir).max(Vec3::ZERO)
    }
}

pub(super) fn clamp_indirect(radiance: Vec3) -> Vec3 {
    let peak = radiance.max_element();
    if peak > INDIRECT_CLAMP {
        radiance * (INDIRECT_CLAMP / peak)
    } else {
        radiance
    }
}

pub(crate) fn cosine_sample(normal: Vec3, rng: &mut Rng) -> Vec3 {
    let (u1, u2) = (rng.next_f32(), rng.next_f32());
    let r = u1.sqrt();
    let phi = TAU * u2;
    let local = Vec3::new(r * phi.cos(), r * phi.sin(), (1.0 - u1).max(0.0).sqrt());
    let (t, b) = normal.any_orthonormal_pair();
    (t * local.x + b * local.y + normal * local.z).normalize()
}
