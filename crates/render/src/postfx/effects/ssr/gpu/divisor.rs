use crate::postfx::effects::ssr;
use glam::Vec3;

use super::fixture::{draw, eye, paint, place, renderer, rgb, tuned, Surface, H, MIRROR, RED, W};
use crate::{RenderView, Renderer, OFFSCREEN_FORMAT};
use rusty_components::SsrAlgorithm;
use rusty_core::settings::quality::EffectQuality;
use rusty_scene::create::{create_entity, Primitive};
use rusty_scene::Scene;

const GLOSSY: Surface = ([0.9; 3], 1.0, 0.12);

/// `None`: SSR off.
fn at(floor: Surface, divisor: Option<u32>) -> Scene {
    let (s, _) = tuned(divisor.is_some(), floor, RED, |v| {
        v.ssr.quality = EffectQuality::Custom;
        v.ssr.resolution_divisor = divisor.unwrap_or(1);
    });
    s
}

fn frames(r: &mut Renderer, scene: &Scene, n: u32) -> (Vec<u8>, RenderView) {
    let mut view = RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, W, H);
    let mut out = Vec::new();
    for _ in 0..n {
        out = draw(r, &mut view, scene, &eye());
    }
    (out, view)
}

/// The red SSR adds below the cube: its centre, and its mean colour's gain.
fn reflection(on: &[u8], off: &[u8]) -> ([f32; 2], [f32; 3]) {
    let (mut centre, mut colour, mut sum, mut n) = ([0.0; 2], [0.0; 3], 0.0, 0.0);
    for (x, y) in (H / 2..H).flat_map(|y| (0..W).map(move |x| (x, y))) {
        let (a, b) = (rgb(on, (x, y)), rgb(off, (x, y)));
        let gain = [0, 1, 2].map(|c| (a[c] - b[c]) as f32);
        let red = gain[0] - gain[2];
        if red > 20.0 {
            centre = [centre[0] + x as f32 * red, centre[1] + y as f32 * red];
            colour = [0, 1, 2].map(|c| colour[c] + gain[c]);
            (sum, n) = (sum + red, n + 1.0);
        }
    }
    assert!(n > 50.0, "the floor reflects the cube: {n} pixels");
    (centre.map(|c| c / sum), colour.map(|c| c / n))
}

/// Measured on lavapipe alone: 0.53 at most, since an edge between two marched pixels is
/// halved, and 0.5.
const MOVED_PIXELS: f32 = 1.0;
const COLOUR_LEVELS: f32 = 4.0;

#[test]
fn gpu_a_glossy_reflection_marched_at_half_keeps_its_place_and_colour() {
    let Some(mut r) = renderer() else { return };
    let mut shot = |d| frames(&mut r, &at(GLOSSY, d), 1).0;
    let off = shot(None);
    let full = reflection(&shot(Some(1)), &off);
    let half = reflection(&shot(Some(2)), &off);
    eprintln!("[ssr] centre and colour: full {full:.2?}, half {half:.2?}");
    for (a, b) in full.0.iter().zip(half.0) {
        assert!((a - b).abs() <= MOVED_PIXELS, "it moved: {a} to {b}");
    }
    for (a, b) in full.1.iter().zip(half.1) {
        assert!((a - b).abs() <= COLOUR_LEVELS, "its colour: {a} to {b}");
    }
}

/// A glossy shelf seen against the floor's red, above the cube's top, so its rays miss it.
fn shelf(divisor: Option<u32>) -> Scene {
    let mut s = at(GLOSSY, divisor);
    let shelf = create_entity(&mut s, "Shelf", Some(Primitive::Box));
    let (at, size) = (Vec3::new(0.0, 1.1, -1.12), Vec3::new(0.16, 0.004, 0.2));
    place(&mut s, shelf, at, size);
    paint(&mut s, shelf, "shelf", ([0.1, 0.9, 0.1], 1.0, 0.12));
    s
}

#[test]
fn gpu_the_floors_reflection_does_not_cross_onto_a_parallel_shelf_before_it() {
    let Some(mut r) = renderer() else { return };
    let mut shot = |s: Scene| frames(&mut r, &s, 1).0;
    let (off, bare) = (shot(shelf(None)), shot(at(GLOSSY, None)));
    let (full, quarter) = (shot(shelf(Some(1))), shot(shelf(Some(4))));
    let on_shelf = |x: u32, y: u32| {
        let (a, b) = (rgb(&off, (x, y)), rgb(&bare, (x, y)));
        (a[1] - a[0]) - (b[1] - b[0]) > 20
    };
    // Its rim's pixels are part floor themselves.
    let inside = |&(x, y): &(u32, u32)| (0..9).all(|i| on_shelf(x + i % 3 - 1, y + i / 3 - 1));
    let pixels: Vec<_> = (1..H - 1)
        .flat_map(|y| (1..W - 1).map(move |x| (x, y)))
        .filter(inside)
        .collect();
    let apart = |a: &[u8], b: &[u8], p| {
        let (a, b) = (rgb(a, p), rgb(b, p));
        (0..3).map(|c| (a[c] - b[c]).abs()).max().unwrap()
    };
    let worst = (pixels.iter().map(|&p| apart(&quarter, &full, p))).max();
    eprintln!("[ssr] {} shelf pixels, {worst:?} apart", pixels.len());
    assert!(pixels.len() > 25, "{} shelf pixels", pixels.len());
    assert!(worst <= Some(6), "the floor's reflection bled by {worst:?}");
}

#[test]
fn gpu_a_mirror_marches_every_pixel_at_any_divisor() {
    let Some(mut r) = renderer() else { return };
    let (full, v) = frames(&mut r, &at(MIRROR, Some(1)), 1);
    assert_eq!(
        ssr::blocks_size(&v.post_fx),
        None,
        "full needs no smaller targets"
    );
    for d in [2, 3, 4] {
        let (shot, v) = frames(&mut r, &at(MIRROR, Some(d)), 1);
        let blocks = (W.div_ceil(d), H.div_ceil(d));
        assert_eq!(ssr::blocks_size(&v.post_fx), Some(blocks));
        assert!(shot == full, "divisor {d} changed a mirror");
    }
}

#[test]
fn gpu_only_an_accumulated_march_moves_in_its_blocks_and_it_replays_the_same() {
    let Some(mut r) = renderer() else { return };
    let mut pattern = |algorithm| {
        let mut s = at(GLOSSY, Some(2));
        let cam = s.find_entity_by_name("Camera").unwrap();
        s.world.post_processing_mut(cam).unwrap().ssr.algorithm = algorithm;
        let mut run = |n| frames(&mut r, &s, n).0;
        (run(2) != run(3), run(3) == run(3))
    };
    assert_eq!(pattern(SsrAlgorithm::Approximation), (false, true));
    assert_eq!(pattern(SsrAlgorithm::PbrAccumulation), (true, true));
}
