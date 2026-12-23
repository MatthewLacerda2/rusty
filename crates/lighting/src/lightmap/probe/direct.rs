//! A `Baked` light never renders live and a probe's rays meet surfaces, never a lamp, so each
//! one reaching a probe unoccluded is added as an SH delta that `Sh9::eval` reads back as `radiance
//! · max(cos, 0)` to L2 accuracy. `HalfLambert` rescales each band (`DiffuseModel::sh_band_scale`)
//! so the read-back is the squared wrap exactly. Falloff and cones match `trace::arrival`.

use glam::{Vec2, Vec3, Vec4};

use super::super::input::{BakeScene, LightShape};
use super::super::lights::area;
use super::super::rays::Rays;
use super::super::trace::{arrival, Tracer, T_MIN};
use rusty_scene::lighting::sh::Sh9;

pub(super) fn direct_sh(scene: &BakeScene, rays: &Rays, p: Vec3) -> Sh9 {
    let mut sh = Sh9::zero();
    for (i, light) in scene.lights.iter().enumerate() {
        if !light.bakes_direct {
            continue;
        }
        let mut add = |u: Vec2, weight: f32| {
            if let Some((to_light, distance, received)) = arrival(light, p, u) {
                let share = rays.reaching(i, p, to_light, (T_MIN, distance));
                if share != Vec3::ZERO {
                    sh.add_sample(to_light, received * share, weight);
                }
            }
        };
        match light.shape {
            LightShape::Area(area) if area.reaches(p) => {
                let weight = 1.0 / (area::GRID * area::GRID) as f32;
                area::grid().for_each(|u| add(u, weight));
            }
            LightShape::Area(_) => {}
            _ => add(Vec2::ZERO, 1.0),
        }
    }
    sh.band_scaled(scene.diffuse.sh_band_scale())
}

/// The `Baked` lights' share of each probe, alone.
#[doc(hidden)]
pub fn baked_direct_sh(scene: &BakeScene, positions: &[Vec3]) -> Vec<Sh9> {
    let rays = Rays::of(scene);
    positions
        .iter()
        .map(|&p| direct_sh(scene, &rays, p))
        .collect()
}

/// A test hook: each probe's occlusion, alone. Per channel, the share of one shadow ray that
/// reaches its `Mixed` light. A NaN position stays unoccluded.
#[doc(hidden)]
pub fn mixed_occlusion(scene: &BakeScene, positions: &[Vec3]) -> Vec<Vec4> {
    let rays = Rays::of(scene);
    let tracer = Tracer::new(scene, &rays);
    positions.iter().map(|&p| tracer.mask(p)).collect()
}
