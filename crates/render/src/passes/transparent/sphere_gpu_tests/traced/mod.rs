//! *Ray-traced refraction*: what the glass shows that the screen does not hold.

mod march;
mod near;
mod quiet;
mod skinned;

use crate::postfx::effects::ssr;
use glam::Vec3;

use super::super::custom_gpu_tests::slab;
use super::{at, ball, camera, glass, glow};
use crate::{readback, RenderView, Renderer, OFFSCREEN_FORMAT};
use rusty_components::{MaterialAsset, RefractionModel};
use rusty_scene::create::default_post_processing;
use rusty_scene::{Camera, FogMode, Scene};

const SIDE: u32 = 160;
const RED: [f32; 3] = [1.0, 0.0, 0.0];
/// Behind the camera: no ray meets it.
const NO_WALL: f32 = 60.0;
/// Where the ball's rays leave the screen, to both sides.
const RIM: [f32; 2] = [0.82, -0.82];

fn traced(refraction_model: RefractionModel) -> MaterialAsset {
    MaterialAsset {
        ray_traced_refraction: true,
        ..glass(refraction_model)
    }
}

fn flag(scene: &mut Scene, on: bool) {
    let look = scene.materials.get_mut("ball").unwrap();
    look.ray_traced_refraction = on;
}

fn solid(scene: &mut Scene, name: &str, place: (Vec3, Vec3), is_static: bool) -> u32 {
    let id = slab(scene, name, place, glow(RED));
    scene.world.set_static(id, is_static);
    id
}

/// The ball under a green sky, a red wall to each side out of view.
fn between_walls(is_static: bool) -> Scene {
    let mut scene = ball(traced(RefractionModel::Sphere), NO_WALL);
    for (name, x) in [("Left", -9.0), ("Right", 9.0)] {
        let place = (Vec3::new(x, 0.0, -3.0), Vec3::new(0.2, 30.0, 20.0));
        solid(&mut scene, name, place, is_static);
    }
    scene
}

struct Shown {
    side: u32,
    view: RenderView,
    px: Vec<u8>,
    texels: u64,
}

impl Shown {
    fn new(r: &Renderer) -> Self {
        Self::sized(r, SIDE)
    }

    fn sized(r: &Renderer, side: u32) -> Self {
        Self {
            side,
            view: RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, side, side),
            px: Vec::new(),
            texels: 0,
        }
    }

    fn draw(&mut self, r: &mut Renderer, scene: &Scene, eye: &Camera) {
        let out = self.view.color_target_view().unwrap();
        r.render(&mut self.view, scene, eye, &out, false);
        let target = self.view.color_target().unwrap();
        self.px = readback::read_texture_rgba8(&r.device, &r.queue, target, self.side, self.side);
        self.texels = r.frame_counters.refraction_ray_texels;
    }

    fn rim(&self) -> [[i32; 3]; 2] {
        RIM.map(|across| at(&self.px, across, 0.0))
    }

    /// The red pixels of the left half and of the right.
    fn reds(&self) -> [usize; 2] {
        let red = |p: &[u8]| p[0] > 120 && p[1] < 100 && p[2] < 100;
        let all = self.px.chunks(4).enumerate();
        let all = all
            .filter(|(_, p)| red(p))
            .map(|(i, _)| i as u32 % self.side);
        let (left, right): (Vec<u32>, Vec<u32>) = all.partition(|x| *x < self.side / 2);
        [left.len(), right.len()]
    }
}

#[test]
fn gpu_a_wall_out_of_view_shows_through_the_glass_only_by_its_ray_at_every_divisor() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(SIDE, SIDE) else {
        return;
    };
    let mut shown = Shown::new(&r);
    for is_static in [true, false] {
        let mut scene = between_walls(is_static);
        for divisor in [1, 2, 4] {
            r.quality.ray_traced_refraction.trace_resolution_divisor = divisor;
            shown.draw(&mut r, &scene, &camera());
            let reds = shown.reds();
            assert!(reds.iter().all(|&n| n > 8), "over {divisor}: {reds:?}");
            // The ball is six tenths of the view across.
            let all = u64::from((SIDE / divisor).pow(2));
            assert!((all / 8..all * 3 / 5).contains(&shown.texels), "{divisor}");
        }
        flag(&mut scene, false);
        shown.draw(&mut r, &scene, &camera());
        assert_eq!(shown.reds(), [0, 0], "the screen has none");
        assert_eq!(shown.texels, 0);
    }
}

#[test]
fn gpu_a_moving_wall_shows_where_it_went() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(SIDE, SIDE) else {
        return;
    };
    let mut scene = between_walls(false);
    let mut shown = Shown::new(&r);
    shown.draw(&mut r, &scene, &camera());
    let both = shown.reds();
    assert!(both.iter().all(|&n| n > 8), "{both:?}");
    let left = scene.find_entity_by_name("Left").unwrap();
    scene.world.transform_mut(left).unwrap().position.y = 40.0;
    shown.draw(&mut r, &scene, &camera());
    // The ball turns left to right: its right side looked left.
    assert_eq!(shown.reds(), [both[0], 0]);
}

#[test]
fn gpu_a_ray_that_hits_nothing_shows_the_sky_and_not_the_screens_edge() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(SIDE, SIDE) else {
        return;
    };
    let mut scene = ball(traced(RefractionModel::Sphere), NO_WALL);
    // As wide as the screen, and no wider.
    let wall = (Vec3::new(0.0, 0.0, -6.0), Vec3::new(9.6, 30.0, 0.1));
    solid(&mut scene, "Wall", wall, true);
    r.quality.ray_traced_refraction.trace_resolution_divisor = 1;
    let mut shown = Shown::new(&r);
    shown.draw(&mut r, &scene, &camera());
    assert!(shown.reds().iter().all(|&n| n > 8), "the wall");
    for [red, green, _] in shown.rim() {
        assert!(green > red + 100, "past it: {red} {green}");
    }
    assert!(shown.texels > 0, "a ray looked");
}

#[test]
fn gpu_a_traced_wall_in_thick_fog_is_fog() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(SIDE, SIDE) else {
        return;
    };
    let mut scene = between_walls(true);
    scene.fog.mode = FogMode::Exponential;
    (scene.fog.density, scene.fog.start) = (2.0, 0.0);
    scene.fog.color = Vec3::new(0.0, 0.0, 1.0);
    let mut shown = Shown::new(&r);
    shown.draw(&mut r, &scene, &camera());
    for [red, _, blue] in shown.rim() {
        assert!(blue > red + 100, "{red} {blue}");
    }
    assert!(shown.texels > 0, "a ray looked");
}

#[test]
fn gpu_a_rays_hit_is_lit_by_the_surface_cache_where_it_runs() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(SIDE, SIDE) else {
        return;
    };
    let mut scene = between_walls(true);
    let camera_id = scene.add_entity("Camera".to_owned());
    scene.world.set_camera(camera_id, Some(Default::default()));
    let mut volume = default_post_processing();
    volume.surface_cache.active = true;
    (volume.bloom.active, volume.ssao.active) = (false, false);
    scene.world.set_post_processing(camera_id, Some(volume));
    let mut shown = Shown::new(&r);
    for _ in 0..2 {
        shown.draw(&mut r, &scene, &camera());
    }
    assert!(
        ssr::holds_cached_rays(&shown.view.post_fx),
        "the cache's shader"
    );
    assert!(shown.reds().iter().all(|&n| n > 8), "{:?}", shown.reds());
}
