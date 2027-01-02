//! The chain run alone, with no renderer: a device, this crate's effects and their passes.

use std::sync::LazyLock;

use crate::effects::{ChainPasses, Effects};
use crate::grade::GradeBake;
use rusty_gpu::ops::Staging;
use rusty_gpu::shaders::ShaderRegistry;
use rusty_gpu::test_gpu::{device_or_skip, Gpu};
use rusty_gpu::timing::GpuTimer;

/// This crate's effects, none registered from above.
pub(crate) fn own() -> &'static Effects {
    static OWN: LazyLock<Effects> = LazyLock::new(|| Effects::with(&[]));
    &OWN
}

/// Holds a headless budget slot until dropped: never park it in a static.
pub(crate) struct Stage {
    pub(crate) bake: GradeBake,
    pub(crate) passes: ChainPasses,
    pub(crate) timer: GpuTimer,
    pub(crate) staging: Staging,
    // Declared last: its slot frees after everything made from it.
    pub(crate) gpu: Gpu,
}

impl Stage {
    pub(crate) fn or_skip() -> Option<Self> {
        let gpu = device_or_skip()?;
        let device = &gpu.device;
        let mut registry = registry();
        Some(Self {
            bake: GradeBake::new(device, &mut registry, own()),
            passes: ChainPasses::new(device, &mut registry),
            timer: GpuTimer::new(device, &gpu.queue),
            staging: Staging::new(device),
            gpu,
        })
    }
}

pub(crate) fn registry() -> ShaderRegistry {
    ShaderRegistry::new(rusty_shadergen::engine_shader_dir())
}
