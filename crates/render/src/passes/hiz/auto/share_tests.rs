//! The share of a camera's triangles the cull hides, beside their number.

use super::tests::{culled, Camera, CITY};
use super::RETRY;
use rusty_core::frame_stats::CullWhy::{self, *};

/// A view of `whole` triangles, `saved` of them hidden.
fn hides(whole: u64, saved: u64) -> (u64, u64) {
    (whole, whole - saved)
}

/// The view a camera settles on, from off.
fn settles(view: (u64, u64)) -> CullWhy {
    Camera::new().walk(RETRY, view)[RETRY as usize - 1]
}

/// Drawn and saved as the desktop measured them; `docs/api/Lighting.md`, *Auto*, has the times.
#[test]
fn the_measured_levels_each_go_the_faster_way() {
    let dense = hides(650_000, 327_000);
    let (tower_bar, cozy_coffee) = (hides(918_000, 232_000), hides(2_877_000, 175_000));
    let ways = [dense, tower_bar, cozy_coffee, CITY].map(settles);
    assert_eq!(ways, [HidesEnough, HidesLittle, HidesLittle, HidesEnough]);
}

#[test]
fn a_share_that_hovers_between_the_two_never_switches() {
    let hover = |k: u32| hides(1_000_000, 310_000 + u64::from(k % 9) * 10_000);
    let mut on = Camera::new();
    on.walk(20, hides(1_000_000, 500_000));
    let mut off = Camera::new();
    for k in 0..4 * RETRY {
        assert_eq!(on.with(k as f32, hover(k), true), HidesEnough, "frame {k}");
        assert_ne!(off.with(k as f32, hover(k), true), HidesEnough, "frame {k}");
    }
    let whys = on.walk(20, hides(1_000_000, 290_000));
    assert_eq!(whys.last(), Some(&HidesLittle), "under both: off");
}

/// `tower-bar` gains nothing saving 232,000: no share of that few is known to pay.
#[test]
fn a_large_share_of_too_few_triangles_does_not_pay() {
    let whys = Camera::new().walk(4 * RETRY, hides(500_000, 200_000));
    assert!(!whys.contains(&HidesEnough), "40%, but few");
    assert_eq!(settles(hides(500_000, 290_000)), HidesLittle);
    assert_eq!(settles(hides(500_000, 300_000)), HidesEnough);
    let mut on = Camera::new();
    on.walk(20, CITY);
    assert_eq!(culled(&on.walk(20, hides(500_000, 250_000))), 20);
    let whys = on.walk(20, hides(500_000, 230_000));
    assert_eq!(whys.last(), Some(&HidesLittle));
}
