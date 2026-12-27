use super::*;
use crate::postfx::effects::surface_cache::wanted;
use crate::postfx::params::PostSource;
use rusty_components::PostProcessingComponent;
use rusty_core::settings::quality::{EffectQuality, QualityPresets};
use rusty_core::settings::GraphicsSettings;
use rusty_scene::view_mode::ViewMode;

fn grid(cell: f32, rings: u32) -> Grid {
    Grid { cell, rings }
}

/// What a camera of `volume` draws with under the preset.
fn picked(volume: &PostProcessingComponent, preset: &str) -> SurfaceCacheQuality {
    let post = PostSource {
        volume: Some(volume),
        ..PostSource::default()
    };
    let graphics = GraphicsSettings {
        quality: QualityPresets::default().values(Some(preset)),
        ..GraphicsSettings::default()
    };
    wanted(post, graphics, ViewMode::SHADED).unwrap().quality
}

#[test]
fn a_level_is_the_running_preset_s_and_custom_the_volume_s_own() {
    let mut volume = PostProcessingComponent::default();
    volume.surface_cache.active = true;
    let unnamed = ["Low", "Medium", "High"].map(|preset| picked(&volume, preset).patch_size);
    assert_eq!(unnamed, [0.5, 0.25, 0.25], "each preset's `High`");
    volume.surface_cache.quality = EffectQuality::Medium;
    let sizes = ["Low", "Medium", "High"].map(|preset| picked(&volume, preset).patch_size);
    assert_eq!(sizes, [1.0, 0.5, 0.25]);
    volume.surface_cache.quality = EffectQuality::Custom;
    volume.surface_cache.rays = 7;
    assert_eq!(picked(&volume, "High").rays, 7);
    assert_eq!(picked(&volume, "High").patch_size, 0.25, "the default's");
}

#[test]
fn a_file_s_wild_custom_values_are_held() {
    let mut volume = PostProcessingComponent::default();
    let s = &mut volume.surface_cache;
    (s.active, s.quality) = (true, EffectQuality::Custom);
    (s.patch_size, s.rings) = (f32::NAN, 0);
    (s.rays, s.resolution_divisor) = (u32::MAX, u32::MAX);
    let held = picked(&volume, "Medium");
    assert_eq!((held.patch_size, held.rings), (0.25, 1));
    assert_eq!((held.rays, held.resolution_divisor), (16, 4));
    for (file, kept) in [(-1.0, 0.25), (f32::INFINITY, 2.0)] {
        volume.surface_cache.patch_size = file;
        assert_eq!(picked(&volume, "Medium").patch_size, kept);
    }
}

#[test]
fn the_seeded_levels_reach_as_far_and_differ_in_what_they_hold() {
    let levels = QualityPresets::default().values(None).surface_cache;
    let grids = [levels.low, levels.medium, levels.high].map(|q| Grid::of(&q));
    assert_eq!(grids.map(Grid::reach), [128.0; 3]);
    assert_eq!(grids.map(Grid::capacity), [6_144, 16_384, 20_480]);
    assert_eq!(grids.map(|g| g.entries() >> 18), [18, 24, 30]);
}

/// Seen from as far as a gather reads a patch, 1.6 cells.
#[test]
fn a_wall_of_ten_centimetres_ends_the_light_in_the_widest_cell_there_is() {
    assert_eq!(grid(0.5, 4).walls(), [1.005, 1.015]);
    assert_eq!(grid(0.25, 1).walls(), [1.005, 1.015]);
    for wide in [grid(0.5, 4), grid(1.0, 4), grid(2.0, 6)] {
        let [hard_by, past] = wide.walls();
        let way = 1.6 * wide.size(wide.rings - 1);
        assert!(1.0 < hard_by && hard_by < past, "{hard_by} {past}");
        assert!(way * past < way + 0.1, "{past} over {way} m");
    }
}
