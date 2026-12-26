use super::super::super::Reg;
use super::knobs::{self, register_flag, register_quality, register_refusing};
use crate::api::ApiCell;
use rusty_components::PostProcessingComponent;
use rusty_edit::authoring::rendering::post_processing::surface_cache as ops;
use rusty_scene::Scene;

pub(super) fn register(lua: &mlua::Lua, table: &mlua::Table, scene: ApiCell<Scene>) -> Reg {
    let cx = (table, scene);
    let active = |vc: &PostProcessingComponent| vc.surface_cache.active;
    register_flag(lua, cx, "SurfaceCacheActive", active, ops::set_active)?;
    let quality = |vc: &PostProcessingComponent| vc.surface_cache.quality;
    register_quality(lua, cx, "SurfaceCacheQuality", quality, ops::set_quality)?;
    let size = |vc: &PostProcessingComponent| vc.surface_cache.patch_size;
    register_refusing(lua, cx, "SurfaceCachePatchSize", size, ops::set_patch_size)?;
    let rings = |vc: &PostProcessingComponent| vc.surface_cache.rings;
    register_refusing(lua, cx, "SurfaceCacheRings", rings, ops::set_rings)?;
    let rays = |vc: &PostProcessingComponent| vc.surface_cache.rays;
    register_refusing(lua, cx, "SurfaceCacheRays", rays, ops::set_rays)?;
    let divisor = |vc: &PostProcessingComponent| vc.surface_cache.resolution_divisor;
    let set = ops::set_resolution_divisor;
    register_refusing(lua, cx, "SurfaceCacheResolutionDivisor", divisor, set)?;
    knobs::register(lua, table, scene, ops::EFFECT.knobs)
}
