//! The cache as it comes and goes.

use super::*;
use crate::postfx::effects::ssr;
use rusty_components::RenderMode;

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
fn gpu_the_translucents_ray_texture_goes_with_the_last_of_them() {
    let Some(mut r) = renderer() else {
        return;
    };
    let mut s = hall(|_| {});
    let glass = s.materials.get_mut("mirror").unwrap();
    (glass.render_mode, glass.receive_ssr) = (RenderMode::Transparent, Some(true));
    let mut view = view(&r);
    for (yaw, held) in [(AT_MIRROR, true), (AT_WALL, false), (AT_MIRROR, true)] {
        shot(&mut r, &mut view, &s, yaw, 2);
        assert!(
            ssr::holds_cached_rays(&view.post_fx),
            "the opaque rays run on"
        );
        assert_eq!(ssr::holds_transparent_rays(&view.post_fx), held, "at {yaw}");
    }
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
        assert_eq!(ssr::holds_cached_rays(&view.post_fx), on);
        frame
    });
    assert!(shots[0] == shots[2], "a pixel changed");
    let [off, on] = [&shots[0], &shots[1]].map(|f| middle(f).x);
    assert!(on > off + 0.05, "the cache lights the hit: {off} to {on}");
}
