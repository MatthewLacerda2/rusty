//! Test hooks: the CPU's twin of the GPU tracer's direct half, for `render`'s tests to hold the
//! two equal within noise.

use super::super::bake::triangles;
use super::super::input::BakeScene;
use super::super::raster::TexelPoint;
use super::super::rays::Rays;
use super::super::rng::{stream_seeds, Rng};
use super::{TexelLight, Tracer};
use glam::Vec3;
use rusty_scene::lighting::settings::BakeSettings;

/// Each `(mesh, point)`'s validity, direct light, its direction and shadowmask, drawn from the
/// streams the GPU tracer draws from ([`stream_seeds`]); no indirect light.
pub fn direct_texels(
    scene: &BakeScene,
    settings: &BakeSettings,
    texels: &[(u64, TexelPoint)],
) -> Vec<TexelLight> {
    let rays = Rays::build(triangles(scene));
    let tracer = Tracer::new(scene, &rays);
    let seeds = stream_seeds(settings.seed);
    let light = |&(mesh, p): &(u64, TexelPoint)| {
        let index = p.index as u64;
        let mut probes = Rng::new(seeds.probes, mesh, index);
        if !tracer.valid(
            p.position,
            p.normal,
            settings.backface_tolerance,
            &mut probes,
        ) {
            return TexelLight::INSIDE;
        }
        let mut rng = Rng::new(seeds.direct, mesh, index);
        let shown = tracer.shown(
            p.position,
            p.normal,
            settings.direct_sample_count(),
            &mut rng,
        );
        TexelLight {
            indirect: Vec3::ZERO,
            indirect_dir: Vec3::ZERO,
            ..super::Paths::default().light(1, &shown)
        }
    };
    texels.iter().map(light).collect()
}

/// The first `n` draws of the texel stream `Rng::new(seed, mesh, texel)`.
pub fn rng_floats(seed: u64, mesh: u64, texel: u64, n: usize) -> Vec<f32> {
    let mut rng = Rng::new(seed, mesh, texel);
    (0..n).map(|_| rng.next_f32()).collect()
}
