//! Hits lit by the surface cache: a mirror shows the white wall behind the camera.

mod lit;
mod switched;

use glam::{Quat, Vec3};

use super::super::fixture::{draw, linear, paint, place, renderer, Surface, H, W};
use crate::test_gpu::ssil::{medium_cache, point};
use crate::{RenderView, Renderer, OFFSCREEN_FORMAT};
use rusty_components::{LightMode, PostProcessingComponent, SsrTracing, Tonemap};
use rusty_scene::create::{create_entity, create_live_light, default_post_processing, Primitive};
use rusty_scene::{Camera, Scene};

const WHITE: Surface = ([0.8; 3], 0.0, 1.0);
const RED: Surface = ([0.8, 0.02, 0.02], 0.0, 1.0);
const GLASS: Surface = ([1.0; 3], 1.0, 0.0);
const SETTLED: u32 = 96;
/// Lavapipe: 8% off for bounced light, 9 for lamps, whose highlight a hit leaves out.
const TOLERANCE: f32 = 0.15;

/// Unlit, over a red floor.
fn hall(tune: impl FnOnce(&mut PostProcessingComponent)) -> Scene {
    let mut s = Scene::new();
    s.flat_ambient();
    (s.skybox_path, s.ambient_color) = (String::new(), Vec3::ZERO);
    let cam = s.add_entity("Camera".into());
    s.world.set_camera(cam, Some(Default::default()));
    let mut volume = default_post_processing();
    (volume.bloom.active, volume.ssao.active) = (false, false);
    volume.tonemapping.mode = Tonemap::None;
    (volume.ssr.active, volume.ssr.tracing) = (true, SsrTracing::Mixed);
    volume.surface_cache = medium_cache();
    volume.surface_cache.active = true;
    tune(&mut volume);
    s.world.set_post_processing(cam, Some(volume));
    for (name, at, size, surface) in [
        (
            "floor",
            Vec3::new(0.0, -0.1, 0.0),
            Vec3::new(8.0, 0.2, 8.0),
            RED,
        ),
        (
            "wall",
            Vec3::new(0.0, 2.0, 4.1),
            Vec3::new(8.0, 4.0, 0.2),
            WHITE,
        ),
        (
            "mirror",
            Vec3::new(0.0, 2.0, -4.1),
            Vec3::new(8.0, 4.0, 0.2),
            GLASS,
        ),
    ] {
        let id = create_entity(&mut s, name, Some(Primitive::Box));
        place(&mut s, id, at, size);
        paint(&mut s, id, name, surface);
        s.world.set_static(id, true);
    }
    s
}

/// Straight down: the wall is lit off the floor alone.
fn noon(s: &mut Scene) {
    let sun = create_live_light(s, "Sun", Primitive::DirectionalLight);
    s.world.transform_mut(sun).unwrap().rotation =
        Quat::from_rotation_arc(Vec3::NEG_Z, Vec3::NEG_Y);
}

fn lamp(s: &mut Scene, at: Vec3, color: Vec3) {
    let id = s.add_entity("Lamp".into());
    s.world.transform_mut(id).unwrap().position = at;
    let mut light = point(3.0, LightMode::Realtime);
    (light.color, light.range, light.cast_shadows) = (color, 8.0, true);
    s.world.set_light(id, Some(light));
}

fn eye(yaw: f32) -> Camera {
    Camera::new(Vec3::new(0.0, 1.5, 0.0), yaw, 0.0)
}
const AT_MIRROR: f32 = -90.0;
const AT_WALL: f32 = 90.0;

/// Linear.
fn about(frame: &[u8], (x, y): (u32, u32)) -> Vec3 {
    let all = (0..25).map(|i| linear(frame, (x + i % 5 - 2, y + i / 5 - 2)));
    all.map(Vec3::from).sum::<Vec3>() / 25.0
}

fn shot(r: &mut Renderer, view: &mut RenderView, s: &Scene, yaw: f32, frames: u32) -> Vec<u8> {
    let mut last = Vec::new();
    for _ in 0..frames {
        last = draw(r, view, s, &eye(yaw));
    }
    last
}

fn view(r: &Renderer) -> RenderView {
    RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, W, H)
}

/// Spots `x` metres along the wall: in the mirror, 12 m off, then turned about to, 4 off.
fn both(r: &mut Renderer, s: &Scene, spots: &[f32]) -> Vec<[Vec3; 2]> {
    let mut view = view(r);
    let mirrored = shot(r, &mut view, s, AT_MIRROR, SETTLED);
    let direct = shot(r, &mut view, s, AT_WALL, 8);
    let tan = (eye(0.0).fov.to_radians() / 2.0).tan() * W as f32 / H as f32;
    let px = |x: f32, far: f32| ((x / far / tan * 0.5 + 0.5) * W as f32) as u32;
    let at = |&x: &f32| {
        let seen = about(&mirrored, (px(x, 12.0), H / 2));
        [seen, about(&direct, (px(-x, 4.0), H / 2))]
    };
    let found: Vec<_> = spots.iter().map(at).collect();
    eprintln!("[ssr] in the mirror, directly: {found:?}");
    found
}

fn alike([mirrored, direct]: [Vec3; 2]) -> bool {
    mirrored.distance(direct) < TOLERANCE * direct.length()
}

fn middle(frame: &[u8]) -> Vec3 {
    about(frame, (W / 2, H / 2))
}
