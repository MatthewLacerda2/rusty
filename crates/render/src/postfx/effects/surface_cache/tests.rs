use std::mem::{offset_of, size_of};

use glam::Vec3;

use super::level::Grid;
use super::targets::Patch;
use super::uniform::{corner, grid, CacheUniform};
use super::{wanted, Plan, CELLS, KEEP, TILE};
use crate::gpu::uniform_layout_tests::{assert_members, wgsl_struct_in};
use crate::postfx::params::PostSource;
use rusty_components::PostProcessingComponent;
use rusty_core::settings::graphics_options::GraphicsOption;
use rusty_core::settings::quality::SurfaceCacheQuality;
use rusty_core::settings::GraphicsSettings;
use rusty_scene::view_mode::ViewMode;

const PROBE: &str = "#import surface_cache::cache::cache\n#import surface_cache::patch::Patch\n\
@group(1) @binding(0) var<storage, read> patches: array<Patch>;\n\
@fragment fn fs_main() -> @location(0) vec4<f32> {\n\
    return patches[0].light[0] + cache.blend;\n\
}\n";

#[test]
fn the_uniform_and_a_patch_match_the_shaders() {
    let pairs = [
        ("inv_view_proj", offset_of!(CacheUniform, inv_view_proj)),
        ("view_proj", offset_of!(CacheUniform, view_proj)),
        ("eye", offset_of!(CacheUniform, eye)),
        ("forward", offset_of!(CacheUniform, forward)),
        ("origin", offset_of!(CacheUniform, origin)),
        ("corners", offset_of!(CacheUniform, corners)),
        ("grid", offset_of!(CacheUniform, grid)),
        ("frame", offset_of!(CacheUniform, frame)),
        ("keep", offset_of!(CacheUniform, keep)),
        ("rays", offset_of!(CacheUniform, rays)),
        ("blend", offset_of!(CacheUniform, blend)),
        ("screen", offset_of!(CacheUniform, screen)),
        ("rings", offset_of!(CacheUniform, rings)),
        ("hard_by", offset_of!(CacheUniform, hard_by)),
        ("past", offset_of!(CacheUniform, past)),
        ("spare", offset_of!(CacheUniform, spare)),
    ];
    let found = wgsl_struct_in(PROBE, "CacheParams");
    assert_members(found, "CacheParams", &pairs, size_of::<CacheUniform>());
    let pairs = [
        ("position", offset_of!(Patch, position)),
        ("seen", offset_of!(Patch, seen)),
        ("normal", offset_of!(Patch, normal)),
        ("blended", offset_of!(Patch, blended)),
        ("cell", offset_of!(Patch, cell)),
        ("side", offset_of!(Patch, side)),
        ("light", offset_of!(Patch, light)),
        ("recent", offset_of!(Patch, recent)),
        ("variance", offset_of!(Patch, variance)),
        ("watched", offset_of!(Patch, watched)),
        ("brought", offset_of!(Patch, brought)),
        ("carried", offset_of!(Patch, carried)),
        ("dimmer", offset_of!(Patch, dimmer)),
        ("met", offset_of!(Patch, met)),
        ("glows", offset_of!(Patch, glows)),
        ("bounce", offset_of!(Patch, bounce)),
        ("bounce_recent", offset_of!(Patch, bounce_recent)),
        ("bounce_variance", offset_of!(Patch, bounce_variance)),
        ("bounce_frames", offset_of!(Patch, bounce_frames)),
        ("glowed", offset_of!(Patch, glowed)),
        ("moved", offset_of!(Patch, moved)),
        ("next", offset_of!(Patch, next)),
        ("walls", offset_of!(Patch, walls)),
        ("stirred", offset_of!(Patch, stirred)),
    ];
    let found = wgsl_struct_in(PROBE, "Patch");
    assert_members(found, "Patch", &pairs, size_of::<Patch>());
}

#[test]
fn every_pixel_of_a_tile_asks_once_a_turn_and_a_seen_patch_outlives_it() {
    let turn = TILE * TILE;
    let eye = || super::uniform::Eye {
        view_proj: glam::Mat4::IDENTITY,
        position: Vec3::ZERO,
        forward: Vec3::X,
    };
    let (quality, intensity) = (SurfaceCacheQuality::default(), 1.0);
    let (plan, rings) = (Plan { intensity, quality }, Grid::of(&quality));
    let at = |frame| CacheUniform::new(&eye(), Vec3::ZERO, (frame, plan, rings), (64, 64)).grid[3];
    let mut asked: Vec<u32> = (1..=turn).map(at).collect();
    asked.sort_unstable();
    assert_eq!(asked, (0..turn).collect::<Vec<_>>());
    const { assert!(KEEP > TILE * TILE, "forgotten between two of its turns") };
    const {
        assert!(
            KEEP < 241,
            "past `place.wgsl`'s last age a camera's patch has"
        )
    };
}

#[test]
fn the_grid_covers_a_part_tile_and_each_ring_centres_on_the_camera() {
    assert_eq!(grid((1920, 1080)), [240, 135]);
    assert_eq!(grid((1, 9)), [1, 2]);
    let rings = Grid::of(&SurfaceCacheQuality::default());
    for ring in 0..rings.rings {
        let cell = rings.size(ring);
        let half = CELLS as f32 * cell / 2.0;
        for eye in [Vec3::ZERO, Vec3::new(-100.3, 7.1, 1000.0)] {
            let lo = corner(eye, cell).as_vec3() * cell;
            let off = eye - (lo + half);
            assert!(
                off.min_element() >= 0.0 && off.max_element() <= cell,
                "{ring}: {off}"
            );
        }
    }
}

#[test]
fn it_runs_shaded_or_in_its_own_view_where_the_volume_and_the_player_allow_it() {
    let mut volume = PostProcessingComponent::default();
    let runs = |volume: &PostProcessingComponent, graphics, mode: &str| {
        let post = PostSource {
            volume: Some(volume),
            ..PostSource::default()
        };
        let plan = wanted(post, graphics, ViewMode::parse(mode).unwrap());
        plan.map(|plan| plan.intensity)
    };
    let mut graphics = GraphicsSettings::default();
    assert_eq!(runs(&volume, graphics, "Shaded"), None, "off by default");
    volume.surface_cache.active = true;
    for mode in [
        "Shaded",
        "SurfaceCache",
        "IndirectOnly",
        "IndirectSource",
        "LightingOnly",
    ] {
        assert_eq!(runs(&volume, graphics, mode), Some(1.0), "{mode}");
    }
    assert_eq!(runs(&volume, graphics, "Normals"), None);
    for (file, kept) in [(f32::NAN, 1.0), (-1.0, 0.0), (9.0, 4.0), (0.5, 0.5)] {
        volume.surface_cache.intensity = file;
        assert_eq!(runs(&volume, graphics, "Shaded"), Some(kept), "{file}");
    }
    graphics.options.set(GraphicsOption::SurfaceCache, false);
    assert_eq!(
        runs(&volume, graphics, "Shaded"),
        None,
        "the player's option"
    );
}
