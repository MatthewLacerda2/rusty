//! What a lamp's tiles do when the atlas changes size.

use glam::Vec3;

use super::super::persist_tests::light;
use super::super::plan::{AtlasPlan, MAX_TILE};
use super::super::view::{Frame, Reach};
use super::super::{ShadowSlots, Tile};
use super::AtlasSize;
use crate::clusters::LocalLight;
use rusty_scene::{Camera, LightType};

/// Lamps the camera sees whole from the origin, each wanting the largest tiles.
fn row(n: usize) -> Vec<LocalLight> {
    let at = |i: usize| Vec3::new(i as f32 * 0.1, 0.0, -3.0);
    (0..n)
        .map(|i| light(LightType::Point, at(i), 1.0))
        .collect()
}

fn plan(slots: &mut ShadowSlots, lights: &[LocalLight], size: AtlasSize, lit: bool) -> AtlasPlan {
    let requests: Vec<_> = lights.iter().map(|&light| (light, lit)).collect();
    let ids: Vec<u32> = (0..lights.len() as u32).collect();
    let camera = Camera::new(Vec3::ZERO, -90.0, 0.0);
    let frame = Frame {
        lights: &requests,
        ids: &ids,
        view_proj: camera.build_view_projection(1.0),
        eye: Vec3::ZERO,
        size,
        reach: Reach::ENDLESS,
    };
    slots.plan(None, &frame, |id| (id as usize) < lights.len())
}

fn of_light(plan: &AtlasPlan, light: usize) -> &[Tile] {
    let (_, first) = plan.shadows.iter().find(|s| s.0 == light).unwrap();
    &plan.tiles[*first as usize..][..6]
}

#[test]
fn a_larger_atlas_moves_no_whole_tile_and_a_halved_one_grows_the_next_frame() {
    let size = AtlasSize::holding(16 * 16);
    let mut slots = ShadowSlots::default();
    let lamps = row(4);
    let crowded = plan(&mut slots, &lamps, size, true);
    let whole = |plan: &AtlasPlan| -> Vec<Tile> {
        let whole = plan.tiles.iter().filter(|t| t.size == MAX_TILE);
        whole.copied().collect()
    };
    let before = whole(&crowded);
    assert!(!before.is_empty() && before.len() < 24, "control");
    let larger = AtlasSize::holding(24 * 16);
    slots.refit(larger);
    let after = plan(&mut slots, &lamps, larger, true);
    assert_eq!(whole(&after).len(), 24, "none halved");
    assert!(before.iter().all(|tile| after.tiles.contains(tile)));
}

#[test]
fn a_smaller_atlas_moves_no_tile_that_fits_and_idle_ones_make_way() {
    let size = AtlasSize::UNSAID;
    let half = AtlasSize::holding(8 * 16);
    let mut slots = ShadowSlots::default();
    let lamps = row(2);
    let both = plan(&mut slots, &lamps, size, true);
    assert!(slots.in_view() == size, "twelve of sixteen");
    slots.vacate(half);
    assert!(slots.in_view() == size, "in view: neither gives way");
    let still = plan(&mut slots, &lamps, size, true);
    assert_eq!(still.tiles, both.tiles);

    let dark = plan(&mut slots, &lamps, size, false);
    assert!(dark.tiles.is_empty() && slots.in_view() == AtlasSize::LEAST);
    slots.vacate(half);
    slots.refit(half);
    let back = plan(&mut slots, &lamps[..1], half, true);
    let [first, second] = [0, 1].map(|i| of_light(&both, i));
    let low = |tiles: &[Tile]| tiles.iter().all(|t| t.origin[1] + t.size <= 1024);
    assert!(low(first) && !low(second), "control");
    assert_eq!(back.tiles, first);
}
