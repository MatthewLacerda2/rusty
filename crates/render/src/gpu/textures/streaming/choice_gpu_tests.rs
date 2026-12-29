//! The player's budget choice, through the graphics settings the renderer is handed.

use super::gpu_tests::{boxes, dropped, gradient, settle};
use crate::Renderer;
use rusty_asset::MapRef;
use rusty_core::settings::texture_budget::TextureBudget;
use rusty_core::settings::GraphicsSettings;
use rusty_scene::Scene;

const RES: u32 = 256;

/// Over a preset of 1 MB, as a script's `Set` and `Reset` hand it to the renderer.
fn choose(r: &mut Renderer, scene: &Scene, mb: Option<u32>, maps: &[&MapRef]) -> u64 {
    let mut graphics = GraphicsSettings {
        texture_budget: mb.map(TextureBudget::new),
        ..Default::default()
    };
    graphics.quality.texture_streaming.budget_mb = 1;
    r.apply_graphics(graphics, 1.0);
    settle(r, scene, RES, maps);
    r.frame_counters.texture_bytes
}

#[test]
fn gpu_the_players_budget_brings_levels_back_and_a_reset_lets_them_go() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    r.stream_textures(true);
    let maps: Vec<_> = (0..4)
        .map(|i| gradient(&format!("choice_{i}"), 512))
        .collect();
    let placed: Vec<_> = maps.iter().map(|m| (m, 4.0)).collect();
    let scene = boxes(&placed);
    let all: Vec<_> = maps.iter().collect();
    let tight = choose(&mut r, &scene, None, &all);
    assert!(tight <= 1 << 20, "{tight} bytes over the preset's 1 MB");
    let chosen = choose(&mut r, &scene, Some(64), &all);
    assert!(chosen > tight, "{chosen} bytes: levels read back");
    let levels: Vec<_> = all.iter().map(|m| dropped(&r, m)).collect();
    assert_eq!(levels, [1; 4], "what the screen size needs");
    let reset = choose(&mut r, &scene, None, &all);
    assert!(reset <= 1 << 20, "{reset} bytes after a reset");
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
