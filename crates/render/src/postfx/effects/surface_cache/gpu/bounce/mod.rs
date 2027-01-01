//! Light past its first bounce, and the lamps a ray's hit is lit by.

mod casting;
mod dim;
mod faded;
mod further;
mod glows;
mod lamps;
mod listed;
mod made;
mod rejected;
mod sought;
mod white;

use super::*;

const BLACK: [f32; 3] = [0.0; 3];

/// [`ssil::floor`]'s volume and camera, its floor sent far off, under no light at all.
fn dark() -> Scene {
    let mut scene = floor();
    scene.ambient_color = Vec3::ZERO;
    let ground = scene.find_entity_by_name("floor").unwrap();
    scene.world.transform_mut(ground).unwrap().position.y = -500.0;
    scene
}

/// A closed room inside `size`, its floor at 0 and its middle at `x`, `z` 0.
pub(super) fn closed(x: f32, size: Vec3, colour: [f32; 3]) -> Scene {
    let mut scene = dark();
    let half = size / 2.0;
    let middle = Vec3::new(x, half.y, 0.0);
    for (axis, name) in ["x", "y", "z"].into_iter().enumerate() {
        for (end, sign) in [("lo", -1.0), ("hi", 1.0)] {
            let mut at = middle;
            at[axis] += sign * (half[axis] + 0.1);
            let mut wall = size + 0.4;
            wall[axis] = 0.2;
            ssil::block(&mut scene, &format!("{name} {end}"), (at, wall), colour);
        }
    }
    scene
}

/// The mean light of every patch held, seen or not.
fn everywhere(r: &Renderer, view: &RenderView) -> f32 {
    let all: Vec<f32> = (slots(r, view).iter())
        .filter(|p| p.blended > 0)
        .map(|p| p.irradiance().x)
        .collect();
    all.iter().sum::<f32>() / all.len().max(1) as f32
}
