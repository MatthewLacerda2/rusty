//! Baked lightmaps for static meshes with a second UV: a CPU path tracer bakes bounce, sky,
//! emission and `Baked` lights' direct light per texel, and the light probes.
//! `rays` and `raster` are shared with `lighting::mesh_maps`.
//!
//! The CPU bake is a pure function of (scene, settings, seed), on any thread count. The GPU's
//! [`PassTracer`] repeats its bits on one adapter and driver, and meets the CPU within noise.

mod atlas;
mod bake;
mod density;
use rusty_scene::lighting::page::encode;
mod filter;
mod gather;
mod input;
mod lights;
mod maps;
mod pages;
mod paint;
mod probe;
mod progress;
mod raster;
mod rays;
mod rng;
mod sides;
mod skin;
mod trace;

pub use atlas::{
    check_page_count, max_map_edge, pack, packing, page_count, AtlasPage, LightmapAtlas, Packing,
    MAX_PAGES, PAD,
};
pub(crate) use bake::pool::run as run_pool;
// A test hook: `dev::bake::lightmap`'s memory test bakes on a fixed number of workers.
#[doc(hidden)]
pub use bake::bake_on;
pub use bake::{
    bake, bake_progressive, bake_progressive_with, bake_with_progress, BakeTexels, BakeView,
    ChartLight, Lightmap, LightmapDenoiser, Pass, PassAsk, PassProgress, PassSamples, PassSink,
    PassTracer, ASSEMBLE_ALONE, VIEW_BATCH,
};
pub use density::Density;
pub use encode::{
    decode_direction, decode_mask, decode_rgbm, encode_directions, encode_masks, encode_texels,
};
pub use gather::UnreadScene;
pub use input::{BakeLight, BakeMesh, BakeRun, BakeScene, LightShape, Unlit};
pub use lights::area::AreaShape;
pub use lights::{assign_channels, taken_lights, MaskChannels, TakenLights, MASK_CHANNELS};
pub use maps::{AlphaMap, Clip, KeptAverage, MapAverage, MapEncoding, MapReads};
pub use pages::{colour_page, direction_levels, direction_page, level_count, levels, mask_levels};
pub use paint::{sample_count, Corner, Drawn, Paint, Sheet};
pub use probe::{bake_probes, ProbeLight};
// Test hooks.
#[doc(hidden)]
pub use probe::{baked_direct_sh, mixed_occlusion};
pub use progress::{BakeObserver, BakeProgress};
pub use raster::TexelPoint;
pub(crate) use raster::{
    fill_rest, rasterize_claims, rasterize_surface, world_per_uv, Areas, Claim, Surface,
};
pub use raster::{lightmap_size, MIN_RESOLUTION};
pub use rays::{cast, triangles, CastAnswer, Tri, NO_LAMP};
pub(crate) use rays::{Hit, Rays};
pub(crate) use rng::Rng;
pub use rng::{stream_seeds, StreamSeeds};
#[cfg(feature = "dev")]
#[doc(hidden)]
pub use trace::bench::{trace_texels, TraceCost};
pub(crate) use trace::cosine_sample;
// Test hooks: the GPU tracer's.
pub use skin::{CutTri, Cutout, Skin};
#[doc(hidden)]
pub use trace::hook::{direct_texels, rng_floats, traced_texels};
pub use trace::TexelLight;
pub use trace::{
    source_table, EmitTriRow, EmitterRow, GridFrame, GridItem, SourceTable, NO_EMITTER,
};
// The knobs the bake reads, in the scope of the tests' `use super::*`.
#[cfg(test)]
use rusty_scene::lighting::settings::{BakeSettings, Denoiser, MAX_PAGE};

#[cfg(test)]
mod ambient_tests;
#[cfg(test)]
mod area_reach_tests;
#[cfg(test)]
mod area_tests;
#[cfg(test)]
mod buried_tests;
#[cfg(test)]
mod casting_tests;
#[cfg(test)]
mod coat_tests;
#[cfg(test)]
mod coverage_tests;
#[cfg(test)]
mod cutout_tests;
#[cfg(test)]
mod denoise_tests;
#[cfg(test)]
mod density_tests;
#[cfg(test)]
mod direction_tests;
#[cfg(test)]
mod emission_tests;
#[cfg(test)]
mod falloff_tests;
#[cfg(test)]
mod gather_tests;
#[cfg(test)]
mod import_tests;
#[cfg(test)]
mod inset_tests;
#[cfg(test)]
mod lamp_mesh_tests;
#[cfg(test)]
mod mask_tests;
#[cfg(test)]
mod occlusion_map_tests;
#[cfg(test)]
mod order_tests;
#[cfg(test)]
mod pages_bc_tests;
#[cfg(test)]
mod pages_tests;
#[cfg(test)]
mod painted_tests;
#[cfg(test)]
mod pane_seen_tests;
#[cfg(test)]
mod pane_tests;
#[cfg(test)]
mod pass_tests;
#[cfg(test)]
mod pool_made_tests;
#[cfg(test)]
mod pool_tests;
#[cfg(test)]
mod preview_denoise_tests;
#[cfg(test)]
mod prioritize_tests;
#[cfg(test)]
mod probe_check_tests;
#[cfg(test)]
mod probe_direct_tests;
#[cfg(test)]
mod progress_tests;
#[cfg(test)]
mod progressive_tests;
#[cfg(test)]
mod projection_tests;
#[cfg(test)]
mod run_bake_tests;
#[cfg(test)]
mod run_tests;
#[cfg(test)]
mod scale_tests;
#[cfg(test)]
mod seam_tests;
#[cfg(test)]
mod shadow_probe_tests;
#[cfg(test)]
mod share_tests;
#[cfg(test)]
mod sides_tests;
#[cfg(test)]
mod skin_tests;
#[cfg(test)]
mod skybox_tests;
#[cfg(test)]
mod slit_probe_tests;
#[cfg(test)]
mod sliver_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tinted_area_tests;
#[cfg(test)]
mod unread_tests;
#[cfg(test)]
mod validity_tests;
#[cfg(test)]
mod vertex_color_tests;
#[cfg(test)]
mod view_tests;
