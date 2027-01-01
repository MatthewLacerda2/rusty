//! *Ray-traced refraction* beside *Mixed*'s own rays: each kind keeps to its own.

use glam::Vec3;

use super::super::super::fixture::{paint, place, MIRROR};
use super::super::{mean, red_share, H, W};
use super::pool;
use crate::{RenderView, Renderer, OFFSCREEN_FORMAT};
use rusty_components::{PostProcessingComponent, RefractionModel, RenderMode, SsrTracing};
use rusty_scene::create::{create_entity, Primitive};
use rusty_scene::Scene;

/// A pool reflecting a cube out of view, and a small glass ball over a corner of it.
fn beside(traced: bool, tune: impl FnOnce(&mut PostProcessingComponent)) -> Scene {
    let mut s = pool(true, tune);
    let ball = create_entity(&mut s, "Ball", Some(Primitive::Sphere));
    place(&mut s, ball, Vec3::new(-0.62, 0.3, -0.2), Vec3::splat(0.2));
    paint(&mut s, ball, "ball", MIRROR);
    let m = s.materials.get_mut("ball").unwrap();
    (m.render_mode, m.alpha, m.metallic) = (RenderMode::Transparent, 0.0, 0.0);
    (m.refraction_model, m.thickness) = (RefractionModel::Sphere, 0.2);
    m.ray_traced_refraction = traced;
    // Out of view: a ray alone finds it.
    let low = create_entity(&mut s, "Low", Some(Primitive::Box));
    let (at, size) = (Vec3::new(-7.0, -2.0, 0.0), Vec3::new(9.0, 0.1, 20.0));
    place(&mut s, low, at, size);
    paint(&mut s, low, "low", ([0.0; 3], 0.0, 1.0));
    s.materials.get_mut("low").unwrap().emissive = [0.0, 0.0, 4.0];
    s.world.set_static(low, true);
    s
}

fn drawn(r: &mut Renderer, scene: &Scene) -> (Vec<u8>, [u64; 2]) {
    let mut view = RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, W, H);
    let px = super::super::shot_in(r, &mut view, scene);
    let c = &r.frame_counters;
    (px, [c.ssr_ray_texels, c.refraction_ray_texels])
}

fn at(divisor: u32) -> u64 {
    u64::from(W.div_ceil(divisor) * H.div_ceil(divisor))
}

/// Moved pixels, and the box round them.
fn moved(a: &[u8], b: &[u8]) -> (usize, (usize, usize)) {
    let pairs = a.chunks(4).zip(b.chunks(4)).enumerate();
    let moved: Vec<usize> = pairs.filter(|(_, (a, b))| a != b).map(|(i, _)| i).collect();
    let right = moved.iter().map(|i| i % W as usize).max().unwrap_or(0);
    let low = moved.iter().map(|i| i / W as usize).max().unwrap_or(0);
    (moved.len(), (right, low))
}

#[test]
fn gpu_a_traced_glass_leaves_mixeds_reflection_as_it_was_whatever_either_divisor() {
    let Some(mut r) = super::super::super::fixture::renderer() else {
        return;
    };
    let (plain, counts) = drawn(&mut r, &beside(false, |_| {}));
    assert!(red_share(&plain) > 0.3, "the pool reflects the cube");
    assert_eq!(counts, [2 * at(2), 0]);
    for divisor in [1, 2, 4] {
        r.quality.ray_traced_refraction.trace_resolution_divisor = divisor;
        let (traced, counts) = drawn(&mut r, &beside(true, |_| {}));
        assert_eq!(counts[0], 2 * at(2), "its own size");
        let ball = 1..at(divisor) / 4;
        assert!(ball.contains(&counts[1]), "{divisor}: {counts:?}");
        let (pixels, (right, _)) = moved(&plain, &traced);
        assert!(pixels > 0, "the ball changed");
        assert!(right < W as usize / 3, "past the ball: {pixels} to {right}");
    }
}

#[test]
fn gpu_one_surface_keeps_its_reflected_and_its_refracted_ray_apart() {
    let Some(mut r) = super::super::super::fixture::renderer() else {
        return;
    };
    let both = |traced: bool, tracing: SsrTracing| {
        let mut s = pool(true, |v| v.ssr.tracing = tracing);
        let m = s.materials.get_mut("floor").unwrap();
        (m.refraction_model, m.thickness) = (RefractionModel::Planar, 0.1);
        m.ray_traced_refraction = traced;
        let under = create_entity(&mut s, "Under", Some(Primitive::Box));
        let (at, size) = (Vec3::new(0.0, -2.0, -2.0), Vec3::new(20.0, 0.1, 20.0));
        place(&mut s, under, at, size);
        paint(&mut s, under, "under", ([0.0; 3], 0.0, 1.0));
        s.materials.get_mut("under").unwrap().emissive = [0.0, 0.1, 0.0];
        s.world.set_static(under, true);
        s
    };
    let (plain, _) = drawn(&mut r, &both(false, SsrTracing::Mixed));
    let (traced, counts) = drawn(&mut r, &both(true, SsrTracing::Mixed));
    assert_eq!(counts, [2 * at(2), at(2)]);
    let shares = [red_share(&plain), red_share(&traced)];
    assert!(shares.iter().all(|&s| s > 0.3), "reflected: {shares:?}");
    let (plain, _) = drawn(&mut r, &both(false, SsrTracing::RayMarching));
    let (traced, counts) = drawn(&mut r, &both(true, SsrTracing::RayMarching));
    assert_eq!(counts, [0, at(2)], "RayMarching traces no reflection");
    let [plain, traced] = [mean(&plain), mean(&traced)];
    assert!(plain[1] > 20, "what is under it shows: {plain:?}");
    let off = (0..3).map(|i| (plain[i] - traced[i]).abs()).max().unwrap();
    // Measured on lavapipe.
    assert!(off <= 3, "no refracted ray reflects: {plain:?} {traced:?}");
}

/// Stripes about as wide as the hit: one mip sharper, they show.
fn striped() -> String {
    let stripe = |x: u32, _| image::Rgba([0, 0, [0, 255][(x / 16 % 2) as usize], 255]);
    let path = rusty_test_support::temp::dir().join("rusty_refraction_stripes.png");
    image::RgbaImage::from_fn(256, 256, stripe)
        .save(&path)
        .unwrap();
    path.to_string_lossy().into_owned()
}

#[test]
fn gpu_a_bent_rays_hit_is_as_sharp_whether_a_reflection_traces_finer_beside_it_or_not() {
    let Some(mut r) = super::super::super::fixture::renderer() else {
        return;
    };
    r.quality.ray_traced_refraction.trace_resolution_divisor = 4;
    // One step leaves the screen: the ray answers.
    r.quality.ray_traced_refraction.steps = 1;
    let mut balls = |receives: bool| {
        let mut s = beside(true, |_| {});
        s.materials.get_mut("floor").unwrap().receive_ssr = Some(receives);
        let low = s.materials.get_mut("low").unwrap();
        (low.emissive, low.emissive_map) = ([0.0, 0.0, 1.0], Some(striped().into()));
        let ball = s.materials.get_mut("ball").unwrap();
        // A ball's own rays spread, which blurs the stripes away.
        (ball.refraction_model, ball.thickness) = (RefractionModel::Planar, 0.01);
        let low = s.find_entity_by_name("Low").unwrap();
        place(
            &mut s,
            low,
            Vec3::new(0.0, -2.0, 0.0),
            Vec3::new(20.0, 0.1, 20.0),
        );
        let (with, counts) = drawn(&mut r, &s);
        s.materials.get_mut("ball").unwrap().ray_traced_refraction = false;
        let (plain, _) = drawn(&mut r, &s);
        (with, plain, counts)
    };
    let (fine, plain, counts) = balls(true);
    assert_eq!(counts[0], 2 * at(2), "the pool's rays, twice as fine");
    let (alone, _, counts) = balls(false);
    assert_eq!(counts[0], at(2), "no ray of the pool's");
    let blue = |px: &[u8], i: usize| i32::from(px[i * 4 + 2]);
    let traced: Vec<usize> = (0..fine.len() / 4)
        .filter(|&i| (blue(&fine, i) - blue(&plain, i)).abs() > 20)
        .collect();
    let apart = traced
        .iter()
        .map(|&i| (blue(&fine, i) - blue(&alone, i)).abs());
    let apart = apart.max().unwrap_or(255);
    eprintln!("[refraction] {} traced, {apart} apart", traced.len());
    assert!(apart <= 4, "the look moved by {apart}");
}
