//! A lightmap bake's tracer: chosen before it starts, then run, `Auto` falling back to the CPU
//! when the GPU fails.

use super::fits::{self, Estimate, Held};
use crate::bake::denoise;
use rusty_lighting::lightmap::{BakeProgress, BakeScene, BakeView, Lightmap, PassSink};
use rusty_render::rays::bake::backend::{BakeAdapter, GpuFacts, VramEstimate};
use rusty_scene::lighting::bake_status::BakeAsk;
use rusty_scene::lighting::settings::{BakeSettings, Denoiser, Lightmapper};

mod choose;
#[doc(hidden)]
pub mod pretend;

pub use choose::{choose, Choice, Needs, Ran};
use pretend::Pretend;

pub struct Plan {
    ran: Ran,
    /// Only when the bake runs on it.
    gpu: Option<BakeAdapter>,
    auto: bool,
    pretend: Pretend,
}

impl Plan {
    /// Refused past the machine's RAM, or past the GPU's free memory unless `ask` ignores it; a
    /// warning goes to the log, which the console shows. `on_cpu` is what a CPU bake would hold.
    pub fn of(
        input: &BakeScene,
        settings: &BakeSettings,
        ask: BakeAsk,
        on_cpu: Held,
    ) -> Result<Self, String> {
        let pretend = pretend::now();
        let auto = settings.lightmapper == Lightmapper::Auto;
        let cpu_ram = fits::here(input, settings, on_cpu);
        if cpu_ram == Estimate::default() {
            // Nothing to trace: no memory check may hold back the probes that bake after it.
            return Ok(Self {
                ran: Ran::cpu("no mesh takes a lightmap"),
                gpu: None,
                auto,
                pretend,
            });
        }
        let machine = pretend.machine.or_else(crate::memory::machine);
        let wants = settings.lightmapper != Lightmapper::Cpu;
        let found = wants.then(BakeAdapter::find).flatten();
        let facts: Option<GpuFacts> = found.as_ref().map(|a| pretend.facts(a.facts()));
        let gpu_ram = fits::here(input, settings, Held::Gpu);
        let mut vram = VramEstimate::of(input);
        if settings.denoiser == Denoiser::Oidn && found.is_some() {
            vram.denoiser = denoise::gpu_vram(pretend.denoiser(), settings.page());
        }
        let needs = Needs {
            vram,
            ram: gpu_ram.peak(),
            machine: machine.map(|m| m.total),
        };
        let choice = choose(settings, facts.as_ref(), needs, ask)?;
        if let Some(line) = &choice.warning {
            log::warn!("[LightmapBake] {line}");
        }
        let gpu = found.filter(|_| choice.ran.gpu.is_some());
        match gpu {
            Some(_) => fits::check(gpu_ram, settings, machine)
                .map_err(|why| format!("{why}, or set lightmapper = \"CPU\", which holds less"))?,
            None => fits::check(cpu_ram, settings, machine)?,
        }
        Ok(Self {
            gpu,
            ran: choice.ran,
            auto,
            pretend,
        })
    }

    pub fn ran(&self) -> &Ran {
        &self.ran
    }

    /// `None` maps once cancelled. `cpu` bakes the same scene on the CPU, into the same sink.
    pub fn run(
        &self,
        (input, settings): (&BakeScene, &BakeSettings),
        progress: &BakeProgress,
        (view, sink): (Option<BakeView>, &mut dyn PassSink),
        cpu: impl FnOnce(&mut dyn PassSink) -> Option<Vec<Lightmap>>,
    ) -> Result<(Option<Vec<Lightmap>>, Ran), String> {
        if progress.is_cancelled() {
            return Ok((None, self.ran.clone()));
        }
        let Some(gpu) = &self.gpu else {
            return Ok((cpu(sink), self.ran.clone()));
        };
        let name = self.ran.gpu.as_deref().unwrap_or_default();
        let lose_at = self.pretend.lose_at;
        let why = match gpu.bake(input, settings, progress, (view, &mut *sink), lose_at) {
            Ok(maps) => return Ok((maps, self.ran.clone())),
            Err(_) if progress.is_cancelled() => return Ok((None, self.ran.clone())),
            Err(why) => why,
        };
        if !self.auto {
            return Err(format!(
                "the bake failed on the GPU, {name}: {why}; lightmapper = \"CPU\" bakes without it"
            ));
        }
        let why = format!("Auto: the GPU, {name}, failed: {why}");
        log::warn!("[LightmapBake] {why}; baking again on the CPU");
        progress.restart();
        Ok((cpu(sink), Ran::cpu(why)))
    }
}

#[cfg(test)]
mod denoise_gpu_tests;
#[cfg(test)]
mod edge_gpu_tests;
#[cfg(test)]
mod gpu_tests;
#[cfg(test)]
mod unfit_gpu_tests;
