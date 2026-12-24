use super::fixture::{near, settle, Swap};
use crate::motion::gpu_fixture::{eye, view, H, W};
use crate::test_gpu::culling::{culling_or_skip, floored_or_skip};
use crate::test_gpu::headless_or_skip;
use rusty_components::RenderMode;

#[test]
fn gpu_every_pixel_of_a_fade_is_one_of_the_two_levels() {
    let Some(mut r) = headless_or_skip(W, H) else {
        return;
    };
    for left in [0.25, 0.5, 0.75] {
        let share = Swap::new(left).share_of_first(&mut r);
        assert!(near(share, left), "{share} of the pixels at {left}");
    }
    for (what, mut swap) in [
        ("static", Swap::new(0.5).statics()),
        ("cutout", Swap::new(0.5).drawn_as(RenderMode::Cutout)),
        (
            "transparent",
            Swap::new(0.5).drawn_as(RenderMode::Transparent),
        ),
    ] {
        let share = swap.share_of_first(&mut r);
        assert!(near(share, 0.5), "{what}: {share}");
    }
}

/// A primed frame draws only what its depth prepass kept, so a prepass dropping other pixels
/// would leave holes.
#[test]
fn gpu_the_depth_prepass_drops_the_same_pixels() {
    let Some(mut r) = floored_or_skip(W, H) else {
        return;
    };
    let share = Swap::new(0.5).share_of_first(&mut r);
    assert!(r.frame_counters.primed_passes > 0, "control: it was primed");
    assert!(near(share, 0.5), "{share}");
}

#[test]
fn gpu_the_occlusion_cull_keeps_both_levels() {
    let Some(mut r) = culling_or_skip(W, H) else {
        return;
    };
    let mut swap = Swap::new(0.5);
    let mut v = view(&r);
    let first = settle(&mut r, &mut v, &swap.scene, &eye(0.0), 1);
    let later = settle(&mut r, &mut v, &swap.scene, &eye(0.0), 4);
    assert_eq!(first, later, "culled by its own other level");
    let share = swap.share_of_first(&mut r);
    assert!(near(share, 0.5), "{share}");
}
