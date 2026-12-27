//! Hits lit by the surface cache: a mirror shows the white wall behind the camera.

use glam::{Quat, Vec3};

use super::super::fixture::{draw, linear, paint, place, renderer, Surface, H, W};
use crate::test_gpu::ssil::{medium_cache, point};
use crate::{RenderView, Renderer, OFFSCREEN_FORMAT};
use rusty_components::{LightMode, PostProcessingComponent, RenderMode, SsrTracing, Tonemap};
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
    (light.color, light.range, light.cast_shadows) = (color.into(), 8.0, true);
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

#[test]
fn gpu_a_mirror_shows_a_walls_bounced_colour_as_it_looks_directly() {
    let Some(mut r) = renderer() else {
        return;
    };
    let mut s = hall(|_| {});
    noon(&mut s);
    for spot in both(&mut r, &s, &[-1.5, 0.0, 1.5]) {
        let direct = spot[1];
        assert!(direct.x > 0.05 && direct.x > 5.0 * direct.y, "{direct}");
        assert!(alike(spot), "{spot:?}");
    }
}

#[test]
fn gpu_a_mirror_shows_a_lamp_lit_wall_and_the_lamps_shadow_on_it() {
    let Some(mut r) = renderer() else {
        return;
    };
    let mut s = hall(|v| v.surface_cache.intensity = 0.0);
    lamp(&mut s, Vec3::new(-1.5, 3.4, 2.0), Vec3::new(1.0, 0.2, 0.2));
    lamp(&mut s, Vec3::new(-0.5, 3.4, 2.0), Vec3::new(0.2, 0.2, 1.0));
    let post = create_entity(&mut s, "post", Some(Primitive::Box));
    place(
        &mut s,
        post,
        Vec3::new(0.6, 1.5, 3.0),
        Vec3::new(0.2, 3.0, 1.6),
    );
    paint(&mut s, post, "post", WHITE);
    s.world.set_static(post, true);
    let spots = both(&mut r, &s, &[-2.0, -1.0, 1.5]);
    for spot in &spots[..2] {
        assert!(spot[1].min_element() > 0.02 && alike(*spot), "{spots:?}");
    }
    let shadowed = spots[2][0].length() / spots[0][0].length();
    assert!(shadowed < 0.1, "{shadowed} behind the post");
}

fn middle(frame: &[u8]) -> Vec3 {
    about(frame, (W / 2, H / 2))
}

/// The view is new: no patch is held yet.
#[test]
fn gpu_a_hits_light_starts_as_it_is_without_the_cache_and_never_jumps() {
    let Some(mut r) = renderer() else {
        return;
    };
    let mut s = hall(|_| {});
    s.ambient_color = Vec3::splat(0.5);
    let (mut on, mut off) = (view(&r), view(&r));
    noon(&mut s);
    let mut seen = vec![middle(&shot(&mut r, &mut on, &s, AT_MIRROR, 1))];
    for _ in 0..40 {
        seen.push(middle(&shot(&mut r, &mut on, &s, AT_MIRROR, 1)));
    }
    let cam = s.find_entity_by_name("Camera").unwrap();
    s.world
        .post_processing_mut(cam)
        .unwrap()
        .surface_cache
        .active = false;
    let fallback = middle(&shot(&mut r, &mut off, &s, AT_MIRROR, 1));
    assert!(seen[0].distance(fallback) < 0.01, "{} {fallback}", seen[0]);
    let whole = seen[0].distance(seen[40]);
    let jump = seen.windows(2).map(|w| w[0].distance(w[1]));
    let jump = jump.fold(0.0, f32::max);
    eprintln!(
        "[ssr] {} to {}, by {jump} a frame at most",
        seen[0], seen[40]
    );
    assert!(whole > 0.1 && jump < 0.4 * whole, "{jump} of {whole}");
}

#[test]
fn gpu_the_cache_off_again_leaves_the_mirror_as_it_was_and_holds_no_group() {
    let Some(mut r) = renderer() else {
        return;
    };
    let mut s = hall(|_| {});
    noon(&mut s);
    lamp(&mut s, Vec3::new(-1.5, 3.4, 2.0), Vec3::ONE);
    let cam = s.find_entity_by_name("Camera").unwrap();
    let mut view = view(&r);
    let shots = [false, true, false].map(|on| {
        s.world
            .post_processing_mut(cam)
            .unwrap()
            .surface_cache
            .active = on;
        let frame = shot(&mut r, &mut view, &s, AT_MIRROR, 24);
        assert_eq!(view.post_fx.holds_cached_rays(), on);
        frame
    });
    assert!(shots[0] == shots[2], "a pixel changed");
    let [off, on] = [&shots[0], &shots[1]].map(|f| middle(f).x);
    assert!(on > off + 0.05, "the cache lights the hit: {off} to {on}");
}

#[test]
fn gpu_a_translucents_ray_is_lit_by_the_cache_too() {
    let Some(mut r) = renderer() else {
        return;
    };
    let mut s = hall(|_| {});
    noon(&mut s);
    let glass = s.materials.get_mut("mirror").unwrap();
    (glass.render_mode, glass.receive_ssr) = (RenderMode::Transparent, Some(true));
    let [mirrored, direct] = both(&mut r, &s, &[0.0])[0];
    assert!(mirrored.x > 0.5 * direct.x, "{mirrored} {direct}");
}
