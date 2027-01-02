use crate::postfx::effects::ssil;
use glam::Vec3;

use crate::test_gpu::ssil::{block, floor, lamp, on, patch, renderer, scene, settled, LAMP};
use rusty_components::Ssil;
use rusty_scene::{FogMode, Scene};

fn bounce(r: &mut crate::Renderer, build: impl Fn(Ssil) -> Scene, p: Vec3) -> Vec3 {
    // One hop: a second goes round a partition, as light does.
    let one = Ssil {
        bounces: 1,
        ..on(1.0)
    };
    let lit = settled(r, &build(one), 6);
    let plain = settled(r, &build(Ssil::default()), 1);
    Vec3::from(patch(&lit, p)) - Vec3::from(patch(&plain, p))
}

fn cover(ssil: Ssil, partition: bool) -> Scene {
    let mut scene = floor(ssil);
    let wall = (Vec3::new(0.0, 1.5, -5.1), Vec3::new(6.0, 3.0, 0.2));
    block(&mut scene, "wall", wall, [1.0, 0.05, 0.05]);
    if partition {
        let low = (Vec3::new(0.0, 0.5, -4.0), Vec3::new(6.0, 1.0, 0.1));
        block(&mut scene, "partition", low, [0.9, 0.9, 0.9]);
    }
    lamp(&mut scene, Vec3::new(0.0, 2.2, -4.5), LAMP);
    scene
}

#[test]
fn gpu_a_partition_keeps_the_walls_light_off_the_floor_behind_it() {
    let Some(mut r) = renderer() else { return };
    let p = Vec3::new(1.0, 0.0, -3.5);
    let open = bounce(&mut r, |s| cover(s, false), p).x;
    let covered = bounce(&mut r, |s| cover(s, true), p).x;
    eprintln!("[ssil] the floor's bounce at {p}: {open} open, {covered} behind the partition");
    assert!(open > 0.0 && covered <= open * 0.25, "{covered} vs {open}");
}

#[test]
fn gpu_a_white_floor_alone_bounces_nothing_onto_itself() {
    let Some(mut r) = renderer() else { return };
    // Far out, where a pixel spans the most depth: depth noise must not read as a surface.
    let mut scene = floor(on(4.0));
    let far = lamp(&mut scene, Vec3::new(0.0, 0.6, -18.0), LAMP * 8.0);
    scene.world.light_mut(far).unwrap().range = 10.0;
    let mut v = crate::test_gpu::ssil::view(&r);
    for _ in 0..6 {
        crate::test_gpu::ssil::draw(&mut r, &mut v, &scene, &crate::test_gpu::ssil::eye(0.0));
    }
    let result = ssil::result_texels(&v.post_fx, &r.device, &r.queue);
    let most = result.iter().map(|c| c.max_element()).fold(0.0, f32::max);
    eprintln!("[ssil] a lit floor alone: its brightest bounce {most}");
    assert!(most <= 1e-3, "the floor lit itself: {most}");
}

/// HDR, not the frame: under thick fog the 8-bit frame's rounding of the bounce differs by
/// driver.
fn result(r: &mut crate::Renderer, scene: &Scene) -> Vec<Vec3> {
    let mut v = crate::test_gpu::ssil::view(r);
    for _ in 0..6 {
        crate::test_gpu::ssil::draw(r, &mut v, scene, &crate::test_gpu::ssil::eye(0.0));
    }
    ssil::result_texels(&v.post_fx, &r.device, &r.queue)
}

#[test]
fn gpu_fog_greys_the_bounce_but_never_adds_light() {
    let Some(mut r) = renderer() else { return };
    let build = |fogged: bool| {
        let (mut scene, _) = scene(on(1.0), LAMP * 0.05);
        scene.ambient_color = Vec3::ZERO;
        if fogged {
            scene.fog.mode = FogMode::Exponential;
            (scene.fog.density, scene.fog.start) = (0.3, 0.0);
            scene.fog.color = Vec3::splat(0.8);
        }
        scene
    };
    let clear = result(&mut r, &build(false));
    let fogged = result(&mut r, &build(true));
    let sum = |res: &[Vec3]| res.iter().fold(Vec3::ZERO, |a, c| a + *c);
    let (clear_sum, fog_sum) = (sum(&clear), sum(&fogged));
    eprintln!("[ssil] a dim lamp's bounce over the frame: {clear_sum} clear, {fog_sum} in fog");
    assert!(
        clear_sum.x > 0.0 && fog_sum.x <= clear_sum.x,
        "{fog_sum} vs {clear_sum}"
    );
    // The share is one number per pixel, so the fog's grey comes along and the
    // bounce turns grey; no channel may pass the red one.
    let over = fogged
        .iter()
        .map(|c| c.y.max(c.z) - c.x * 1.01)
        .fold(f32::MIN, f32::max);
    assert!(over <= 1e-5, "the fog added light of its own: {over}");
}
