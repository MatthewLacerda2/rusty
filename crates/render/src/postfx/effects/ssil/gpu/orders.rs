use glam::Vec3;

use crate::test_gpu::ssil::{
    block, draw, eye, floor, lamp, on, renderer, scene, set_bounces, view, LAMP,
};
use crate::{RenderView, Renderer};
use rusty_components::Ssil;

fn total(r: &Renderer, v: &RenderView) -> f32 {
    let result = v.post_fx.ssil_result(&r.device, &r.queue);
    result.iter().map(|c| c.element_sum()).sum()
}

fn after(r: &mut Renderer, v: &mut RenderView, scene: &rusty_scene::Scene, frames: u32) -> f32 {
    for _ in 0..frames {
        draw(r, v, scene, &eye(0.0));
    }
    total(r, v)
}

#[test]
fn gpu_a_changed_bounce_count_never_flashes() {
    let Some(mut r) = renderer() else { return };
    let (mut lit, _) = scene(on(1.0), LAMP);
    let mut v = view(&r);
    set_bounces(&mut lit, 1);
    let mut was = after(&mut r, &mut v, &lit, 8);
    for bounces in [3, 5, 2, 1, 5] {
        set_bounces(&mut lit, bounces);
        let steps: Vec<_> = (0..8).map(|_| after(&mut r, &mut v, &lit, 1)).collect();
        let now = steps[7];
        eprintln!("[ssil] to {bounces} bounces: {was}, then {steps:?}");
        let (lo, hi) = (was.min(now) * 0.95, was.max(now) * 1.05);
        assert!(
            steps.iter().all(|s| (lo..=hi).contains(s)),
            "between what it was and what it settles at"
        );
        was = now;
    }
}

#[test]
fn gpu_more_bounces_never_dim_and_one_holds_no_orders() {
    let Some(mut r) = renderer() else { return };
    let mut at = |bounces| {
        let (lit, _) = scene(Ssil { bounces, ..on(1.0) }, LAMP);
        let mut v = view(&r);
        let light = after(&mut r, &mut v, &lit, 8);
        (light, v.post_fx.ssil_orders())
    };
    let seen = [1, 2, 3, 5].map(&mut at);
    eprintln!("[ssil] light and orders kept at 1, 2, 3, 5 bounces: {seen:?}");
    assert_eq!(seen.map(|s| s.1), [0, 1, 2, 4], "all but the last");
    assert!(seen.windows(2).all(|w| w[1].0 > w[0].0), "each adds light");
}

#[test]
fn gpu_a_cut_starts_every_order_over() {
    let Some(mut r) = renderer() else { return };
    let five = Ssil {
        bounces: 5,
        ..on(1.0)
    };
    let (lit, _) = scene(five, LAMP);
    let (other, _) = scene(five, LAMP);
    let (mut v, mut fresh) = (view(&r), view(&r));
    after(&mut r, &mut v, &lit, 8);
    let cut: Vec<_> = (0..3).map(|_| after(&mut r, &mut v, &other, 1)).collect();
    let new: Vec<_> = (0..3)
        .map(|_| after(&mut r, &mut fresh, &other, 1))
        .collect();
    eprintln!("[ssil] after a cut {cut:?}, in a new view {new:?}");
    assert_eq!((cut[0], new[0]), (0.0, 0.0), "no history, no light");
    // The noise turns by the view's own frame count: measured on lavapipe.
    assert!(
        cut[1] > 0.0 && cut[1] <= new[1] * 1.1,
        "one bounce of light, not five"
    );
}

#[test]
fn gpu_ssr_leaves_the_bounces_alone() {
    let Some(mut r) = renderer() else { return };
    let mut with = |ssr| {
        let (mut lit, _) = scene(on(1.0), LAMP);
        for id in lit.world.ids_with_post_processing() {
            lit.world.post_processing_mut(id).unwrap().ssr.active = ssr;
        }
        lit.materials.get_mut("floor").unwrap().roughness = 0.2;
        let mut v = view(&r);
        let light = after(&mut r, &mut v, &lit, 8);
        (light, r.frame_counters.ssr_surface_passes)
    };
    let (off, on) = (with(false), with(true));
    eprintln!("[ssil] light and SSR's surface passes: {off:?} off, {on:?} on");
    assert_eq!((off.1, on.1), (0, 1), "SSR ran beside it");
    assert!((on.0 / off.0 - 1.0).abs() < 0.01, "{} vs {}", on.0, off.0);
}

#[test]
fn gpu_a_white_box_at_every_bounce_and_full_intensity_stays_bounded() {
    let Some(mut r) = renderer() else { return };
    let mut room = floor(Ssil {
        bounces: 5,
        radius: 10.0,
        ..on(Ssil::MAX_INTENSITY)
    });
    let sides = [
        ("back", Vec3::new(0.0, 1.5, -5.0), Vec3::new(6.0, 3.0, 0.2)),
        ("left", Vec3::new(-2.0, 1.5, -2.0), Vec3::new(0.2, 3.0, 8.0)),
        ("right", Vec3::new(2.0, 1.5, -2.0), Vec3::new(0.2, 3.0, 8.0)),
        ("roof", Vec3::new(0.0, 3.0, -2.0), Vec3::new(6.0, 0.2, 8.0)),
        ("front", Vec3::new(0.0, 1.5, 1.0), Vec3::new(6.0, 3.0, 0.2)),
    ];
    for (name, at, size) in sides {
        block(&mut room, name, (at, size), [1.0; 3]);
    }
    lamp(&mut room, Vec3::new(0.0, 1.5, -3.0), 50.0);
    let mut v = view(&r);
    after(&mut r, &mut v, &room, 40);
    let result = v.post_fx.ssil_result(&r.device, &r.queue);
    let source = v.post_fx.ssil_source(&r.device, &r.queue);
    let most = |c: &[Vec3]| c.iter().map(|c| c.max_element()).fold(0.0, f32::max);
    let (light, first) = (most(&result), most(&source));
    eprintln!("[ssil] a white box: {light} from a source of {first}");
    assert!(result.iter().all(|c| c.is_finite()) && light > 0.0);
    // Each bounce passes on at most what reached it.
    assert!(
        light <= first * Ssil::MAX_INTENSITY * 5.0,
        "it feeds itself"
    );
}
