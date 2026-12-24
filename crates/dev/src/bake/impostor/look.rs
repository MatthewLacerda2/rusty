//! The picture's material: the atlas cut out by its coverage, and the object's own scalars
//! averaged: the masks as drawn, the rest by area with their maps aside.

use glam::Vec3;

use rusty_components::{MaterialAsset, RenderFace, RenderMode};

use super::subject::{mean, Subject};
use super::SHADER;

/// `earlier` is what the last bake's picture wears: its shader, which may be the game's own, stays.
pub(super) fn material(
    subject: &Subject,
    (metallic, roughness): (f32, f32),
    [colour, normal]: [&str; 2],
    earlier: Option<&MaterialAsset>,
) -> MaterialAsset {
    let of = |f: &dyn Fn(&MaterialAsset) -> f32| mean(&subject.worn, |m| Vec3::splat(f(m))).x;
    let transmission = of(&|m| m.transmission);
    let tint = mean(&subject.worn, |m| {
        Vec3::from(m.transmission_color) * m.transmission
    });
    let mut out = MaterialAsset {
        base_color: [1.0; 3],
        base_color_map: Some(colour.into()),
        normal_map: Some(normal.into()),
        metallic,
        roughness,
        specular: of(&|m| m.specular),
        transmission,
        render_mode: RenderMode::Cutout,
        // Lit by the kept normals whichever way its card is wound.
        render_face: RenderFace::Both,
        alpha_cutoff: 0.5,
        // Its card stands where the object's middle is: the object's own shadow, and the card's
        // as the light turned it, would fall across the picture.
        receive_shadows: false,
        receive_decals: false,
        shader: Some(SHADER.into()),
        ..MaterialAsset::default()
    };
    if let Some(m) = earlier.filter(|m| m.shader.is_some()) {
        out.shader = m.shader.clone();
        out.shader_params = m.shader_params.clone();
        out.shader_textures = m.shader_textures.clone();
    }
    if transmission > 0.0 {
        out.transmission_color = (tint / transmission).to_array();
    }
    out
}
