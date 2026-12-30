use glam::Vec3;

use rusty_components::transform::from_euler_degrees;
use rusty_components::LightType;
use rusty_core::color::luminance;
use rusty_scene::{AmbientMode, Scene};
use rusty_snyder::sky::Sky;

use super::environment::{set_ambient_mode, set_skybox, set_skybox_rotation};
use super::rendering::light::{set_color, set_intensity};

/// Puts a baked sky in the scene and turns `light` to its sun or moon: without one the brightest
/// active directional light, as Unity picks its sun. Returns the light it set. A `light` that
/// is not directional is refused, and changes nothing.
pub fn apply_sky(scene: &mut Scene, sky: &Sky, light: Option<u32>) -> Result<Option<u32>, String> {
    if let Some(id) = light {
        let directional = |l: &_| is_directional(l);
        if !scene.world.light(id).is_some_and(|l| directional(&*l)) {
            return Err(format!("entity {id} has no directional light"));
        }
    }
    let from = sky.lit_by();
    if !from.rotation.is_finite() {
        return Err("the light's rotation is not a number".into());
    }
    set_skybox(scene, &sky.path);
    set_skybox_rotation(&mut scene.skybox, 0.0);
    set_ambient_mode(&mut scene.ambient, AmbientMode::Skybox);
    let Some(id) = light.or_else(|| brightest(scene)) else {
        return Ok(None);
    };
    scene
        .world
        .set_world_rotation(id, from_euler_degrees(from.rotation));
    if let Some(mut light) = scene.world.light_mut(id) {
        set_color(&mut light, from.color);
        set_intensity(&mut light, from.intensity);
    }
    Ok(Some(id))
}

fn is_directional(light: &rusty_components::LightComponent) -> bool {
    light.light_type == LightType::Directional
}

/// The first of two as bright.
fn brightest(scene: &Scene) -> Option<u32> {
    let mut best: Option<(u32, f32)> = None;
    for id in scene.world.ids_with_light() {
        let Some(light) = scene.world.light(id) else {
            continue;
        };
        if !is_directional(&light) || !scene.world.is_active_in_hierarchy(id) {
            continue;
        }
        let bright = luminance(light.color.max(Vec3::ZERO)) * light.intensity;
        if best.is_none_or(|(_, most)| bright > most) {
            best = Some((id, bright));
        }
    }
    best.map(|(id, _)| id)
}

#[cfg(test)]
#[path = "sky_tests.rs"]
mod tests;
