//! Integration tests that render, skipping when no adapter exists. Grouped under one
//! `gpu::` path because nextest's `gpu` test group (`.config/nextest.toml`) selects
//! them by it; a test that builds a renderer outside it panics in debug builds
//! (`render::setup::gpu_rule`). Modules and re-exports only: a function here would make every
//! new GPU test's `mod` line run them all (`.github/scripts/gate_content.py`).

pub use brightness::{black_sky, mean, mean_brightness};

mod additive_release;
mod bake_queue_cli;
mod baked_specular;
mod bloom_screenshot;
mod bounds_centre;
mod brightness;
mod camera_background;
mod cascaded_shadows_screenshot;
mod custom_postfx_screenshot;
mod detail_layer;
mod detail_mask;
mod diffuse_model_screenshot;
mod directional_lightmap_screenshot;
#[cfg(feature = "editor")]
mod editor_capture;
mod emissive_factor_screenshot;
mod environment_brdf;
mod fallback_probe_screenshot;
mod fog;
mod frame_stats_render;
mod fxaa_screenshot;
mod gizmo_screenshot;
mod hardware_rays;
mod harness_size_screenshot;
mod hdr_overflow_screenshot;
mod height_map;
mod instancing_budget;
mod kept_shadows_lifecycle;
mod lightmap_formats_screenshot;
mod lightmap_screenshot;
mod linear_data_maps_screenshot;
mod material_maps_screenshot;
mod metal_reflection_screenshot;
mod multi_material_screenshot;
mod normal_convention;
mod normal_emissive_maps_screenshot;
mod normal_matrix_screenshot;
mod occlusion_specular_maps_screenshot;
mod panorama_pole_screenshot;
mod panorama_sky_screenshot;
mod particle;
mod play_restore;
mod postfx;
mod preview_api;
mod preview_material;
mod probe_ambient_screenshot;
mod probe_normalisation_screenshot;
mod proxy_volume_clamp;
mod proxy_volume_screenshot;
mod reflection_probe_off_centre_screenshot;
mod reflection_probe_per_object_screenshot;
mod reflection_probe_seam_screenshot;
mod render_texture_scene;
mod render_texture_screenshot;
mod ribbons_screenshot;
mod runtime_light_shadow;
mod settle_frames;
mod shared_mesh_edit;
mod skinned_shadows_screenshot;
mod skinning_joint_cap;
mod sky_reflection_screenshot;
mod specular_aa_screenshot;
mod ssao_screenshot;
mod stand_ins;
#[cfg(feature = "dev")]
mod stills;
mod stopped_unload_lightmaps;
mod surface_cache_lifecycle;
mod taa_cut_screenshot;
mod taa_quality;
mod test_games;
mod toksvig;
mod transparent_sorting_screenshot;
mod transparent_surfaces;
mod triplanar_edges;
mod triplanar_faces;
mod ui;
mod vertex_colors;
mod view_mode_screenshot;
mod warm;
mod world_ui;
