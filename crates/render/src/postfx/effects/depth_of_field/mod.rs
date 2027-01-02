pub(crate) use rusty_postfx::effects::depth_of_field::*;

mod gpu_fixture;
mod gpu_tests;
mod lens_gpu_tests;
mod overlay_gpu_tests;
mod tile_gpu_tests;

fn holds(pfx: &crate::postfx::PostFx) -> bool {
    pfx.targets.get::<DofTargets>().is_some()
}
