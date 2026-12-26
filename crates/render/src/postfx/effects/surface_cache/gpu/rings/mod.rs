//! A street of 300 m alike along its length, sunlit on one side: what lights the other is the
//! same at any distance.

mod life;
mod pieces;
mod walk;

use super::*;
use crate::motion::gpu_fixture::f16_to_f32;
use crate::readback::read_texture_bytes;
use crate::OFFSCREEN_FORMAT;

const W: u32 = 256;
const H: u32 = 192;

/// Wide enough that a far cell has pixels to ask for it.
pub(super) fn wide(r: &Renderer) -> RenderView {
    RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, W, H)
}

/// Half its width, and its walls' height.
const HALF: f32 = 5.0;
const TALL: f32 = 14.0;

pub(super) fn street() -> Scene {
    let mut scene = floor();
    scene.ambient_color = Vec3::splat(0.02);
    let mut side = |name, x: f32, colour| {
        let at = Vec3::new(x, TALL / 2.0, 0.0);
        ssil::block(&mut scene, name, (at, Vec3::new(0.2, TALL, 300.0)), colour);
    };
    side("shaded", -HALF - 0.1, [0.8; 3]);
    side("sunlit", HALF + 0.1, [0.8, 0.3, 0.3]);
    let ground = scene.find_entity_by_name("floor").unwrap();
    let mut ground = scene.world.transform_mut(ground).unwrap();
    (ground.position.z, ground.scale) = (0.0, Vec3::new(2.0 * HALF, 0.1, 300.0));
    drop(ground);
    sun(&mut scene, Vec3::new(1.0, -0.3, 0.0));
    scene
}

/// Down the street from `z`, or back up it.
pub(super) fn down(z: f32) -> Camera {
    Camera::new(Vec3::new(0.0, 6.0, z), -90.0, 0.0)
}

fn up(z: f32) -> Camera {
    Camera::new(Vec3::new(0.0, 6.0, z), 90.0, 0.0)
}

/// The shaded wall 8 m up.
pub(super) fn on_wall(z: f32) -> Vec3 {
    Vec3::new(-HALF, 8.0, z)
}

/// What the opaque pass takes, by pixel: the light times its share, and the share.
pub(super) fn read(r: &Renderer, view: &RenderView) -> Vec<[f32; 4]> {
    let cache = view.post_fx.targets.get::<SurfaceCache>().expect("runs");
    let full = &cache.sized.value().expect("drawn").screen.full.texture;
    let bytes = read_texture_bytes(&r.device, &r.queue, full, (W, H), 8);
    let half = |t: &[u8], at| f16_to_f32(u16::from_le_bytes([t[at], t[at + 1]]));
    let texel = |t: &[u8]| [0, 2, 4, 6].map(|at| half(t, at));
    bytes.chunks_exact(8).map(texel).collect()
}

/// At a point in view: the light, and its share.
pub(super) fn taken(r: &Renderer, view: &RenderView, cam: &Camera, p: Vec3) -> (Vec3, f32) {
    let ndc = cam
        .build_view_projection(W as f32 / H as f32)
        .project_point3(p);
    assert!(ndc.abs().max_element() < 1.0, "{p} is out of view: {ndc}");
    let x = ((ndc.x * 0.5 + 0.5) * W as f32) as usize;
    let y = ((0.5 - ndc.y * 0.5) * H as f32) as usize;
    let [r, g, b, a] = read(r, view)[y * W as usize + x];
    (Vec3::new(r, g, b) / a.max(1e-3), a)
}

/// Past the finer of the two grids that list lamps.
#[test]
fn gpu_a_lamp_ninety_metres_off_bounces_too() {
    let Some(mut r) = renderer() else {
        return;
    };
    let mut scene = floor();
    scene.ambient_color = Vec3::ZERO;
    let wall = (Vec3::new(0.0, 5.0, -90.0), Vec3::new(20.0, 10.0, 0.2));
    ssil::block(&mut scene, "wall", wall, [0.8; 3]);
    let ground = scene.find_entity_by_name("floor").unwrap();
    scene.world.transform_mut(ground).unwrap().position.z = -80.0;
    ssil::lamp(&mut scene, Vec3::new(0.0, 2.0, -87.0), 40.0);
    let mut view = wide(&r);
    let cam = Camera::new(Vec3::new(0.0, 5.0, 0.0), -90.0, 0.0);
    frames(&mut r, &mut view, &scene, &cam, LONG);
    let held = patches(&r, &view);
    let lit = held
        .iter()
        .filter(|p| p.faces(Vec3::Z) && p.irradiance().x > 1e-3);
    assert!(lit.count() > 4, "of {}", held.len());
}

/// Every ring's patches asked for, and settled.
pub(super) const LONG: u32 = 128 + SETTLED;

#[test]
fn gpu_a_street_is_lit_alike_through_every_ring_and_fades_to_the_ambient_past_the_last() {
    let Some(mut r) = renderer() else {
        return;
    };
    let scene = street();
    let mut view = wide(&r);
    frames(&mut r, &mut view, &scene, &down(100.0), LONG);
    let mut seen = Vec::new();
    for away in [
        10.0f32, 13.0, 14.0, 20.0, 27.0, 30.0, 40.0, 54.0, 62.0, 80.0,
    ] {
        let (light, share) = taken(&r, &view, &down(100.0), on_wall(100.0 - away));
        eprintln!("[surface cache] {away} m off: {light}, share {share}");
        seen.push((away, light.x, share));
    }
    let mean = seen.iter().map(|s| s.1).sum::<f32>() / seen.len() as f32;
    for (away, light, share) in seen {
        assert!(share > 0.95, "{away} m: {share}");
        assert!(
            (light / mean - 1.0).abs() < 0.12,
            "{away} m: {light} of {mean}"
        );
    }
    let shares = [100.0f32, 110.0, 124.0].map(|away| on_wall(100.0 - away));
    let shares = shares.map(|p| taken(&r, &view, &down(100.0), p).1);
    eprintln!("[surface cache] over the last band: {shares:?}");
    assert!(shares.is_sorted_by(|a, b| a > b), "{shares:?}");
    assert!(shares[2] < 0.05 && shares[1] > 0.2 && shares[1] < 0.8);
}
