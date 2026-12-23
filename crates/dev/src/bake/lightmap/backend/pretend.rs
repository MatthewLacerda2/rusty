//! A test hook, `editor`'s too: what this thread's next bakes take the GPU found for.

use std::cell::Cell;

use crate::bake::denoise::device::DeviceKind;
use crate::memory::Machine;
use rusty_render::rays::bake::backend::{BakeAdapter, GpuFacts, Vram};

#[derive(Clone, Copy, Debug, Default)]
pub struct Pretend {
    /// A software adapter passes for a real one.
    pub real: bool,
    pub vram: Option<Vram>,
    /// The largest storage buffer it takes.
    pub buffer: Option<u64>,
    /// The machine's RAM, free and in all.
    pub machine: Option<Machine>,
    /// The pass that loses the device.
    pub lose_at: Option<u32>,
    /// The devices the estimate takes OIDN's GPU ones for.
    pub denoiser: Option<&'static [DeviceKind]>,
}

thread_local! {
    static NOW: Cell<Option<Pretend>> = const { Cell::new(None) };
}

pub fn set(pretend: Pretend) {
    NOW.set(Some(pretend));
}

/// The GPU found, real and with a megabyte of its memory free; `false`, no adapter: skip.
pub fn busy_gpu() -> bool {
    set(Pretend {
        real: true,
        vram: Some(Vram {
            total: 8 << 30,
            free: Some(1 << 20),
        }),
        ..Default::default()
    });
    let found = BakeAdapter::find().is_some();
    assert!(found || !rusty_render::gpu_required(), "no adapter");
    found
}

pub(super) fn now() -> Pretend {
    NOW.get().unwrap_or_default()
}

impl Pretend {
    pub(super) fn denoiser(&self) -> &'static [DeviceKind] {
        self.denoiser.unwrap_or(&DeviceKind::GPUS)
    }

    pub(super) fn facts(&self, found: &GpuFacts) -> GpuFacts {
        GpuFacts {
            name: found.name.clone(),
            software: found.software && !self.real,
            vram: self.vram.or(found.vram),
            buffer: self.buffer.unwrap_or(found.buffer),
        }
    }
}
