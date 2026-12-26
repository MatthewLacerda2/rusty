//! On a camera running the surface cache a stand-in is in the depth it reads, and takes its light.

#[path = "swap.rs"]
mod swap;

use super::super::fade::{arrive, face, mixed};
use super::*;
use crate::test_gpu::ssil;
use rusty_components::{PostProcessingComponent, Ssil};
use rusty_core::color::f16_to_f32;

/// The face the eye sees, and the floor before it.
const FACE: [(f32, f32); 3] = [(0.0, 0.0), (0.6, -0.5), (-0.6, -0.9)];

/// The floor, to the foot of the block ahead.
fn lower(scene: &mut Scene) {
    let floor = scene.find_entity_by_name("floor").expect("made");
    let mut placed = scene.world.transform_mut(floor).expect("placed");
    placed.position.y = -1.05;
}

fn volume(scene: &mut Scene, set: impl Fn(&mut PostProcessingComponent)) {
    for id in scene.world.ids_with_post_processing() {
        set(&mut scene.world.post_processing_mut(id).expect("a volume"));
    }
}

fn frames(r: &mut Renderer, view: &mut RenderView, scene: &Scene, n: u32) {
    let out = view.color_target_view().expect("a target");
    for _ in 0..n {
        r.render(view, scene, &eye(), &out, false);
    }
}

fn view(r: &Renderer) -> RenderView {
    RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, RES, RES)
}

/// The opaque pass's colour at these places on the face, before any post effect.
fn seen(r: &Renderer, view: &RenderView) -> [Vec3; 3] {
    let hdr = &view.post_fx.scene_hdr.texture;
    let px = readback::read_texture_bytes(&r.device, &r.queue, hdr, (RES, RES), 8);
    FACE.map(|(x, y)| {
        let at = Vec3::new(x, y, AHEAD.z + 1.0);
        let ndc = eye().build_view_projection(1.0).project_point3(at);
        let [x, y] = [ndc.x, -ndc.y].map(|c| ((c * 0.5 + 0.5) * RES as f32) as u32);
        let at = ((y * RES + x) * 8) as usize;
        let lane = |i| f16_to_f32(u16::from_le_bytes([px[at + i], px[at + i + 1]]));
        Vec3::new(lane(0), lane(2), lane(4))
    })
}

/// A wall close behind the stand-in, under the ambient alone.
fn corner(on: bool, set: impl Fn(&mut PostProcessingComponent)) -> Scene {
    let mut scene = ssil::floor(Ssil {
        active: false,
        ..Default::default()
    });
    lower(&mut scene);
    scene.ambient_color = Vec3::ONE;
    volume(&mut scene, |v| {
        v.surface_cache.active = on;
        set(v);
    });
    let behind = (Vec3::new(0.0, 0.0, -7.6), Vec3::new(9.0, 9.0, 0.5));
    ssil::block(&mut scene, "blue", behind, [0.1, 0.1, 0.8]);
    scene
}

/// The stand-in is drawn, and not the blue wall behind it.
fn is_red(c: Vec3) -> bool {
    c.x > 0.2 && c.x > 2.0 * c.z
}

#[test]
fn gpu_it_shows_over_its_own_depth_in_every_target_set() {
    let Some(mut r) = renderer() else { return };
    for case in 0..7 {
        // The last clears the prepass's depth and draws over none.
        let (ssil, primed) = (case % 2 == 1, case < 6);
        let (blur, ssr) = [(false, false), (true, false), (false, true)][case / 2 % 3];
        r.depth_priming = primed;
        let mut scene = corner(true, |v| (v.ssil.active, v.ssr.active) = (ssil, ssr));
        for id in scene.world.ids_with_camera() {
            let mut lens = scene.world.camera_mut(id).expect("a camera");
            lens.motion_blur_active = blur;
        }
        let town = Town::spoilt(scene, &[block(AHEAD)], |_| {});
        let mut view = view(&r);
        frames(&mut r, &mut view, &town.scene, 1);
        let c = &r.frame_counters;
        assert_eq!((c.stand_ins, c.primed_passes), (1, u32::from(primed)));
        let [middle, ..] = seen(&r, &view);
        assert!(
            is_red(middle),
            "SSIL {ssil}, blur {blur}, SSR {ssr}, primed {primed}: {middle}"
        );
    }
}

#[test]
fn gpu_a_fading_one_lays_the_depth_of_the_pixels_it_draws() {
    let Some(mut r) = renderer() else { return };
    let mut town = Town::spoilt(corner(true, |_| {}), &[block(AHEAD)], |_| {});
    face(&mut r, &mut town, 1.0);
    let handle = arrive(&mut town);
    let id = town.scene.members(Some(handle))[0];
    // Inside the stand-in, whose whole depth would hide it.
    let mut own = town.scene.world.transform_mut(id).expect("placed");
    own.scale = Vec3::splat(1.98);
    drop(own);
    face(&mut r, &mut town, 1.25);
    let (half, stand_ins) = face(&mut r, &mut town, 1.5);
    assert!(mixed(half) && stand_ins == 1, "{half}");
}

#[test]
fn gpu_with_the_cache_off_no_depth_is_laid_and_ssao_is_not_its_own() {
    let Some(mut r) = renderer() else { return };
    let mut look = |cached, ssao, blocks: &[Block]| {
        let scene = corner(cached, |v| (v.ssao.active, v.ssao.radius) = (ssao, 2.0));
        let town = Town::spoilt(scene, blocks, |_| {});
        let mut view = view(&r);
        frames(&mut r, &mut view, &town.scene, 1);
        (seen(&r, &view), r.frame_counters.draw_calls)
    };
    let ahead = [block(AHEAD)];
    let (bare, without) = look(false, true, &[]);
    let (open, _) = look(false, false, &[]);
    assert!(
        bare[1].z < 0.95 * open[1].z,
        "SSAO darkens the corner: {bare:?}, {open:?}"
    );
    let (off, draws) = look(false, true, &ahead);
    assert_eq!(draws, without + 1, "the scene pass's");
    assert_eq!(off, look(false, false, &ahead).0);
    let without = look(true, true, &[]).1;
    assert_eq!(look(true, true, &ahead).1, without + 2, "and the prepass's");
}
