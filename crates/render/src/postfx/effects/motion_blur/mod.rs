pub(crate) use rusty_postfx::effects::motion_blur::*;

mod gpu_tests;
pub(crate) mod overlay_gpu_tests;
pub(crate) mod stack_order_gpu_tests;

pub(crate) fn holds(pfx: &crate::postfx::PostFx) -> bool {
    pfx.targets.get::<BlurTargets>().is_some()
}
