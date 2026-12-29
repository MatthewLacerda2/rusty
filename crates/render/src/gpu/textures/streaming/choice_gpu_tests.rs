//! The player's budget choice, through the graphics settings the renderer is handed.

use super::gpu_tests::{boxes, dropped, gradient, settle};
use crate::Renderer;
use rusty_asset::MapRef;
use rusty_core::settings::texture_budget::TextureBudget;
use rusty_core::settings::GraphicsSettings;
use rusty_scene::Scene;

const RES: u32 = 64;

fn choose(r: &mut Renderer, scene: &Scene, mb: u32, maps: &[&MapRef]) -> u64 {
    let graphics = GraphicsSettings {
        texture_budget: Some(TextureBudget::new(mb)),
        ..Default::default()
    };
    r.apply_graphics(graphics, 1.0);
    settle(r, scene, RES, maps);
    r.frame_counters.texture_bytes
}

#[test]
fn gpu_the_players_budget_lets_levels_go_and_brings_them_back() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    r.stream_textures(true);
    // Four 2048² maps: over 85 MB whole, past the 64 MB floor.
    let maps: Vec<_> = (0..4)
        .map(|i| gradient(&format!("choice_{i}"), 2048))
        .collect();
    let placed: Vec<_> = maps.iter().map(|m| (m, 4.0)).collect();
    let scene = boxes(&placed);
    let all: Vec<_> = maps.iter().collect();
    let whole = choose(&mut r, &scene, 1024, &all);
    assert!(whole > 64 << 20, "{whole} bytes: over the floor");
    let held = choose(&mut r, &scene, 64, &all);
    assert!(held <= 64 << 20, "{held} bytes resident over 64 MB");
    assert!(all.iter().any(|m| dropped(&r, m) > 0));
    let back = choose(&mut r, &scene, 1024, &all);
    assert!(back > held, "{back} bytes: levels read back over {held}");
}

#[test]
fn gpu_the_scene_view_keeps_the_presets_budget() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    r.quality.texture_streaming.budget_mb = 512;
    r.texture_budget = Some(TextureBudget::new(64));
    assert_eq!(r.texture_budget_mb(false), 64);
    assert_eq!(r.texture_budget_mb(true), 512);
}
