//! A lightmap bake's tracer: chosen before it starts, then run, `Auto` falling back to the CPU
//! when the GPU fails.

use super::fits::Held;
use rusty_lighting::lightmap::{BakeProgress, BakeScene, BakeView, Lightmap, PassSink};
use rusty_render::rays::bake::backend::{BakeAdapter, GpuFacts, VramEstimate};
use rusty_scene::lighting::bake_status::BakeAsk;
use rusty_scene::lighting::settings::{BakeSettings, Lightmapper};

mod choose;
#[doc(hidden)]
pub mod pretend;

pub use choose::{choose, Choice, Ran};
use pretend::Pretend;

pub struct Plan {
    ran: Ran,
    /// Only when the bake runs on it.
    gpu: Option<BakeAdapter>,
    auto: bool,
    pretend: Pretend,
}

impl Plan {
    /// Refused past the GPU's free memory unless `ask` ignores it; a warning goes to the log,
    /// which the console shows.
    pub fn of(input: &BakeScene, settings: &BakeSettings, ask: BakeAsk) -> Result<Self, String> {
        let pretend = pretend::now();
        let wants = settings.lightmapper != Lightmapper::Cpu;
        let found = wants.then(BakeAdapter::find).flatten();
        let facts: Option<GpuFacts> = found.as_ref().map(|a| pretend.facts(a.facts()));
        let needs = VramEstimate::of(input, settings);
        let choice = choose(settings, facts.as_ref(), needs, ask)?;
        if let Some(line) = &choice.warning {
            log::warn!("[LightmapBake] {line}");
        }
        Ok(Self {
            gpu: found.filter(|_| choice.ran.gpu.is_some()),
            ran: choice.ran,
            auto: settings.lightmapper == Lightmapper::Auto,
            pretend,
        })
    }

    pub fn ran(&self) -> &Ran {
        &self.ran
    }

    /// What the bake holds in RAM, `on_cpu` when it runs there.
    pub fn held(&self, on_cpu: Held) -> Held {
        match self.gpu {
            Some(_) => Held::Gpu,
            None => on_cpu,
        }
    }

    /// `None` maps once cancelled. `cpu` bakes the same scene on the CPU, into the same sink.
    pub fn run(
        &self,
        (input, settings): (&BakeScene, &BakeSettings),
        progress: &BakeProgress,
        (view, sink): (Option<BakeView>, &mut dyn PassSink),
        cpu: impl FnOnce(&mut dyn PassSink) -> Option<Vec<Lightmap>>,
    ) -> Result<(Option<Vec<Lightmap>>, Ran), String> {
        let Some(gpu) = &self.gpu else {
            return Ok((cpu(sink), self.ran.clone()));
        };
        let name = self.ran.gpu.as_deref().unwrap_or_default();
        let lose_at = self.pretend.lose_at;
        let why = match gpu.bake(input, settings, progress, (view, &mut *sink), lose_at) {
            Ok(maps) => return Ok((maps, self.ran.clone())),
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
mod edge_gpu_tests;
#[cfg(test)]
mod gpu_tests;
