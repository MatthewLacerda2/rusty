//! The lightmap bake on a GPU: the adapter it would take, and a whole progressive bake on a
//! device of its own, whose every failure comes back as its reason.

use std::any::Any;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Arc, Mutex, PoisonError};

use super::tracer::GpuTracer;
use crate::gpu::memory::card;
use crate::gpu::pipelines::cache::PipelineKeeper;
use rusty_lighting::lightmap::{
    bake_progressive_with, BakeProgress, BakeScene, BakeTexels, BakeView, ChartLight, Lightmap,
    PassAsk, PassProgress, PassSink, PassTracer,
};
use rusty_scene::lighting::settings::BakeSettings;

pub use super::tracer::estimate::VramEstimate;
pub use crate::gpu::memory::card::Vram;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GpuFacts {
    pub name: String,
    /// It draws on the CPU, as lavapipe.
    pub software: bool,
    pub vram: Option<Vram>,
    /// One storage buffer's most bytes.
    pub buffer: u64,
}

#[derive(Debug)]
pub struct BakeAdapter {
    adapter: wgpu::Adapter,
    facts: GpuFacts,
}

impl BakeAdapter {
    pub fn find() -> Option<Self> {
        let adapter = pollster::block_on(crate::setup::headless::bake_adapter())?;
        let info = adapter.get_info();
        let facts = GpuFacts {
            name: info.name,
            software: info.device_type == wgpu::DeviceType::Cpu,
            vram: card::read(&adapter),
            buffer: crate::setup::limits::storage_buffer(&adapter.limits()),
        };
        Some(Self { adapter, facts })
    }

    pub fn facts(&self) -> &GpuFacts {
        &self.facts
    }

    /// `Ok(None)` once cancelled. `lose_at` is a test hook: the pass call that loses the device.
    pub fn bake(
        &self,
        scene: &BakeScene,
        settings: &BakeSettings,
        progress: &BakeProgress,
        (view, sink): (Option<BakeView>, &mut dyn PassSink),
        lose_at: Option<u32>,
    ) -> Result<Option<Vec<Lightmap>>, String> {
        let faults = Faults::default();
        let attempt = || {
            let made = pollster::block_on(crate::setup::headless::bake_device(&self.adapter));
            let (device, queue) = made.map_err(|e| format!("no device: {e}"))?;
            faults.watch(&device);
            let folder = rusty_core::project::pipelines_folder().map(|f| f.join("bake"));
            let _keeper = PipelineKeeper::open(&device, folder);
            if progress.is_cancelled() {
                return Ok(None);
            }
            let tracer = GpuTracer::new((&device, &queue), scene, settings)?;
            faults.check()?;
            if progress.is_cancelled() {
                return Ok(None);
            }
            let mut tracer = Watched {
                tracer,
                device,
                faults: &faults,
                lose_at,
            };
            let on = (view, sink);
            let maps = bake_progressive_with(scene, settings, progress, on, &mut tracer);
            match tracer.tracer.failure() {
                Some(why) => Err(why.to_owned()),
                None => faults.check().map(|()| maps),
            }
        };
        // wgpu panics where a lost device leaves it no error to return.
        let ran = catch_unwind(AssertUnwindSafe(attempt));
        let ran = ran.unwrap_or_else(|panic| Err(panic_text(panic.as_ref())));
        // The device's own first error says more than what it broke afterwards.
        ran.map_err(|why| faults.first().unwrap_or(why))
    }
}

/// The first error a device raised outside any call's result.
#[derive(Clone, Default)]
struct Faults(Arc<Mutex<Option<String>>>);

impl Faults {
    fn watch(&self, device: &wgpu::Device) {
        let (errors, lost) = (self.clone(), self.clone());
        device.on_uncaptured_error(Arc::new(move |e: wgpu::Error| {
            errors.note(match e {
                wgpu::Error::OutOfMemory { .. } => "the GPU ran out of memory".to_owned(),
                e => one_line(&e.to_string()),
            });
        }));
        device.set_device_lost_callback(move |reason, text| {
            lost.note(format!(
                "the GPU device was lost ({reason:?}: {})",
                one_line(&text)
            ));
        });
    }

    fn note(&self, why: String) {
        let mut first = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        first.get_or_insert(why);
    }

    fn first(&self) -> Option<String> {
        let first = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        first.clone()
    }

    fn check(&self) -> Result<(), String> {
        self.first().map_or(Ok(()), Err)
    }
}

/// Stops at the pass a fault was raised in.
struct Watched<'a> {
    tracer: GpuTracer,
    device: wgpu::Device,
    faults: &'a Faults,
    lose_at: Option<u32>,
}

impl PassTracer for Watched<'_> {
    fn begin(&mut self, texels: BakeTexels) {
        self.tracer.begin(texels);
    }

    fn pass(&mut self, ask: PassAsk, progress: PassProgress, out: &ChartLight) -> Option<()> {
        if let Some(left) = self.lose_at.as_mut() {
            if *left == 0 {
                self.device.destroy();
            }
            *left = left.wrapping_sub(1);
        }
        let traced = self.tracer.pass(ask, progress, out);
        traced.filter(|()| self.faults.first().is_none())
    }
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn panic_text(panic: &(dyn Any + Send)) -> String {
    let text = panic.downcast_ref::<&str>().map(|s| s.to_string());
    let text = text.or_else(|| panic.downcast_ref::<String>().cloned());
    one_line(&text.unwrap_or_else(|| "a panic with no message".to_owned()))
}

#[cfg(test)]
mod gpu_tests;
