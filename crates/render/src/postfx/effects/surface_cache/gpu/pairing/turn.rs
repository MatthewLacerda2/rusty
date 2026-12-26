//! One of the two put out or lit beside the other.

use super::*;
use crate::postfx::effects::surface_cache::level::HANDOVER;

const EYE: Vec3 = Vec3::new(0.0, 1.5, -2.0);
/// Rows of floor, by the wall and past any patch from it: one pixel's first light is a few rays'.
const STRIPS: [std::ops::Range<u32>; 2] = [28..36, 48..72];

/// A sun along the floor: all that lights it came off the wall, or is the ambient.
fn lit_wall() -> Scene {
    let (mut scene, sun) = walled();
    scene.world.transform_mut(sun).unwrap().rotation = Quat::IDENTITY;
    scene.ambient_color = Vec3::splat(0.05);
    patches_of(&mut scene, 0.5);
    ssil_on(&mut scene, true);
    scene
}

fn look(r: &mut Renderer, view: &mut RenderView, scene: &Scene) -> [f32; 2] {
    let cam = Camera::new(EYE, -90.0, -30.0);
    frames(r, view, scene, &cam, 1);
    let hdr = &view.post_fx.scene_hdr.texture;
    let size = (ssil::W, ssil::H);
    let bytes = crate::readback::read_texture_bytes(&r.device, &r.queue, hdr, size, 8);
    let half = |b: &[u8]| crate::motion::gpu_fixture::f16_to_f32(u16::from_le_bytes([b[0], b[1]]));
    let texel = |t: &[u8]| Vec3::new(half(&t[..2]), half(&t[2..4]), half(&t[4..6]));
    let lit: Vec<Vec3> = bytes.chunks(8).map(texel).collect();
    STRIPS.map(|rows| {
        let count = rows.len() * ssil::W as usize;
        let strip = &lit[(rows.start * ssil::W) as usize..][..count];
        strip.iter().map(|c| c.element_sum()).sum::<f32>() / count as f32
    })
}

type Event = (&'static str, u32, fn(&mut Scene));

const LEVEL: u32 = HANDOVER + 14;

const EVENTS: [Event; 8] = [
    ("SSIL off", 24, |s| ssil_on(s, false)),
    ("SSIL on", 24, |s| ssil_on(s, true)),
    ("SSIL faded", 24, |s| volume(s, |v| v.ssil.intensity = 0.1)),
    ("the cache coarser", LEVEL, |s| patches_of(s, 1.0)),
    ("the cache finer", LEVEL, |s| patches_of(s, 0.5)),
    ("the cache off", 24, |s| switch(s, false)),
    ("SSIL whole", 40, |s| volume(s, |v| v.ssil.intensity = 1.0)),
    ("the cache on", 64, |s| switch(s, true)),
];

/// The light goes from what it was to what it settles on. A cache that starts holds the first
/// bounce before the rest: a tenth under, for four frames.
#[test]
fn gpu_neither_pops_nor_goes_black_as_the_other_comes_or_goes() {
    let Some(mut r) = renderer() else {
        return;
    };
    let mut scene = lit_wall();
    let mut view = ssil::view(&r);
    let cam = Camera::new(EYE, -90.0, -30.0);
    frames(&mut r, &mut view, &scene, &cam, SETTLED);
    let mut was = look(&mut r, &mut view, &scene);
    for (name, settles, event) in EVENTS {
        event(&mut scene);
        let run: Vec<_> = (0..settles)
            .map(|_| look(&mut r, &mut view, &scene))
            .collect();
        let end = *run.last().unwrap();
        for strip in 0..2 {
            let (from, to) = (was[strip], end[strip]);
            let seen = run.iter().map(|l| l[strip]);
            let least = seen.clone().fold(f32::MAX, f32::min);
            let most = seen.fold(0.0, f32::max);
            eprintln!("[surface cache] {name}: {from} to {to}, by way of {least} and {most}");
            assert!(least > from.min(to) * 0.87, "{name}: down to {least}");
            assert!(most < from.max(to) * 1.05, "{name}: up to {most}");
        }
        was = end;
    }
}

/// A cut, Play and Stop start both over: the ambient, as in a new view, and then the pair.
#[test]
fn gpu_a_cut_and_play_start_both_over_from_the_ambient() {
    let Some(mut r) = renderer() else {
        return;
    };
    let mut scene = lit_wall();
    let mut view = ssil::view(&r);
    let mut fresh = Vec::new();
    for _ in 0..12 {
        fresh.push(look(&mut r, &mut view, &scene));
    }
    let play: fn(&mut Scene) = |s| s.set_playing(true);
    let stop: fn(&mut Scene) = |s| s.set_playing(false);
    for (name, event) in [("Play", play), ("Stop", stop)] {
        event(&mut scene);
        for (n, want) in fresh.iter().enumerate() {
            let now = look(&mut r, &mut view, &scene);
            for (now, want) in now.iter().zip(want) {
                assert!(
                    (now / want - 1.0).abs() < 0.05,
                    "{name}, frame {n}: {now}, not {want}"
                );
            }
        }
    }
}
