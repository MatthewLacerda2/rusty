use glam::{Quat, Vec3};

use super::super::fixture::{eye, frame, project, taa_scene};
use super::super::still::keep;
use crate::motion::gpu_fixture::{H, W};
use crate::postfx::effects::taa::params::Rules;
use crate::{readback, RenderView, Renderer, OFFSCREEN_FORMAT};
use rusty_components::{MaterialAsset, MaterialComponent};
use rusty_core::color::f16_to_f32;
use rusty_core::settings::render_scale::RenderScale;
use rusty_scene::create::{create_entity, Primitive};
use rusty_scene::Scene;

pub(super) const FREE: Rules = Rules {
    moving: true,
    reveal: true,
    locks: false,
};
pub(super) const SCALES: [f32; 2] = [1.0, 0.67];
pub(super) const LINE: &str = "Line";
pub(super) const DEPTH: f32 = -5.0;
pub(super) const GLOW: f32 = 20.0;

/// Metres one output pixel spans on the line's plane.
pub(super) fn pixel() -> f32 {
    let up = project(&eye(0.0), Vec3::new(0.0, 1.0, DEPTH)).y;
    2.0 / (up * H as f32)
}

pub(super) fn block(
    s: &mut Scene,
    name: &str,
    (at, size): (Vec3, Vec3),
    asset: MaterialAsset,
) -> u32 {
    let id = create_entity(s, name, Some(Primitive::Box));
    let mut t = s.world.transform_mut(id).unwrap();
    (t.position, t.scale) = (at, size);
    drop(t);
    s.materials.insert(name.into(), asset);
    s.world
        .set_material(id, Some(MaterialComponent::new(name.to_string())));
    id
}

pub(super) fn unlit(emissive: f32) -> MaterialAsset {
    MaterialAsset {
        base_color: [0.0; 3],
        roughness: 1.0,
        emissive: [emissive; 3],
        ..MaterialAsset::default()
    }
}

/// A dark wall just behind the line's place.
pub(super) fn wall() -> Scene {
    let (mut s, _) = taa_scene(true, false);
    let place = (Vec3::new(0.0, 0.0, -5.2), Vec3::new(40.0, 40.0, 0.2));
    block(&mut s, "Wall", place, unlit(0.02));
    s
}

/// The line's, off the pixel rows.
pub(super) fn tilt() -> Quat {
    Quat::from_rotation_z(0.06)
}

/// The wall under a line `thick` pixels thick, tilted, past both edges.
pub(super) fn lined(thick: f32) -> Scene {
    let mut s = wall();
    let size = Vec3::new(20.0, thick * pixel(), 0.02);
    let id = block(
        &mut s,
        LINE,
        (Vec3::new(0.0, 0.0, DEPTH), size),
        unlit(GLOW),
    );
    s.world.transform_mut(id).unwrap().rotation = tilt();
    s
}

pub(super) fn raise(s: &mut Scene, pixels: f32) {
    let id = s.find_entity_by_name(LINE).unwrap();
    s.world.transform_mut(id).unwrap().position.y = pixels * pixel();
}

pub(super) fn dim(s: &mut Scene, emissive: f32) {
    s.materials.insert(LINE.into(), unlit(emissive));
}

pub(super) fn view_at(r: &Renderer, scale: f32) -> RenderView {
    let mut v = RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, W, H);
    v.set_render_scale(RenderScale::new(scale));
    v.resize(&r.device, W, H);
    v
}

/// Draw a frame under `rules` and read TAA's image, in light.
pub(super) fn step(r: &mut Renderer, v: &mut RenderView, s: &Scene, rules: Rules) -> Vec<f32> {
    if v.post_fx.taa_latest().is_some() {
        keep(v, rules);
    }
    frame(r, v, s, &eye(0.0));
    let texture = v.post_fx.taa_latest().expect("TAA ran");
    light(r, texture, (W, H))
}

/// A half-float image's green, row by row: these scenes are grey.
pub(super) fn light(r: &Renderer, texture: &wgpu::Texture, size: (u32, u32)) -> Vec<f32> {
    let bytes = readback::read_texture_bytes(&r.device, &r.queue, texture, size, 8);
    let green = |t: &[u8]| f16_to_f32(u16::from_le_bytes([t[2], t[3]]));
    bytes.chunks(8).map(green).collect()
}

pub(super) fn steps(
    r: &mut Renderer,
    v: &mut RenderView,
    (s, rules): (&Scene, Rules),
    n: u32,
) -> Vec<f32> {
    (1..n).for_each(|_| drop(step(r, v, s, rules)));
    step(r, v, s, rules)
}

pub(super) fn mean(image: &[f32]) -> f32 {
    image.iter().sum::<f32>() / image.len() as f32
}

pub(super) fn furthest(a: &[f32], b: &[f32]) -> f32 {
    a.iter()
        .zip(b)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0, f32::max)
}
