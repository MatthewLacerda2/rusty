//! Generate Lighting's probe step, stepped once a frame by the editor and run to the end by
//! a script. It bakes planned copies and applies them only at `commit`, so a dropped or
//! failed bake changes nothing.

use std::time::Duration;

use super::lighting::{LightingBakeReport, PlannedProbes};
use super::probe::{write_light, ProbeTrace};
use super::reflection::{out_dir, prune_stale, reflection_dir, UNSAVED};
use super::report::probes::Timeline;
use glam::Vec3;
use rusty_render::Renderer;
use rusty_scene::lighting::probe::ProbeVolume;
use rusty_scene::{ReflectionProbeSet, Scene};
use staged::{ReflectionSnapshot, StagedCubemaps};

mod staged;

/// `step`'s and `commit`'s error when the scene's probes changed; the editor matches it.
pub const PROBES_CHANGED: &str = "the probes changed during the bake, so nothing was applied";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Light { done: usize, total: usize },
    Reflection { done: usize, total: usize },
    Done,
}

pub struct LightingBake {
    /// The reflection probes' alone.
    renderer: Option<Renderer>,
    trace: ProbeTrace,
    said: bool,
    light: ProbeVolume,
    scene_path: Option<String>,
    planned: ReflectionProbeSet,
    kept: Vec<usize>,
    reflections: ReflectionSnapshot,
    staged: StagedCubemaps,
    was: Baseline,
    report: LightingBakeReport,
    times: Timeline,
}

struct Baseline {
    light: Vec<(Vec3, bool)>,
    reflections: ReflectionSnapshot,
}

impl Baseline {
    fn take(scene: &Scene) -> Self {
        let light = scene.probes.probes().iter();
        Self {
            light: light.map(|p| (p.position, p.manual)).collect(),
            reflections: ReflectionSnapshot::take(scene),
        }
    }

    fn changed(&self, scene: &Scene) -> bool {
        let light = scene.probes.probes().iter().map(|p| (p.position, p.manual));
        !light.eq(self.light.iter().copied()) || self.reflections.changed(scene)
    }
}

impl LightingBake {
    pub(super) fn start(
        scene: &Scene,
        scene_path: Option<&str>,
        planned: PlannedProbes,
        report: LightingBakeReport,
    ) -> Result<Self, String> {
        if !planned.reflections.is_empty() {
            scene_path.ok_or(UNSAVED)?;
        }
        let any = !planned.reflections.is_empty();
        let renderer = any
            .then(|| pollster::block_on(Renderer::new_headless(64, 64)))
            .flatten();
        if any && renderer.is_none() {
            log::warn!(
                "[LightingBake] no GPU/software adapter available — skipping the reflection probes"
            );
        }
        Self::on(renderer, scene, scene_path, planned, report)
    }

    fn on(
        mut renderer: Option<Renderer>,
        scene: &Scene,
        scene_path: Option<&str>,
        planned: PlannedProbes,
        mut report: LightingBakeReport,
    ) -> Result<Self, String> {
        if !planned.reflections.is_empty() {
            scene_path.ok_or(UNSAVED)?;
        }
        report.ran_reflection_bake = planned.reflections.is_empty() || renderer.is_some();
        let default = scene.lighting_settings.reflections.resolution;
        Ok(Self {
            trace: ProbeTrace::start(scene, &planned.light, renderer.as_mut())?,
            said: planned.light.is_empty(),
            light: planned.light,
            renderer,
            scene_path: scene_path.map(str::to_owned),
            reflections: ReflectionSnapshot::of(&planned.reflections, default),
            planned: planned.reflections,
            kept: planned.kept,
            staged: StagedCubemaps::default(),
            was: Baseline::take(scene),
            report,
            times: Timeline::default(),
        })
    }

    pub fn step(&mut self, scene: &mut Scene, say: &mut dyn FnMut(String)) -> Result<bool, String> {
        self.step_waiting(scene, say, Duration::ZERO)
    }

    /// [`Self::step`], waiting for the light probes' trace.
    pub(super) fn step_waiting(
        &mut self,
        scene: &mut Scene,
        say: &mut dyn FnMut(String),
        up_to: Duration,
    ) -> Result<bool, String> {
        self.refuse_changed(scene)?;
        self.times.note(self.stage());
        if !std::mem::replace(&mut self.said, true) {
            let total = self.trace.counts().1;
            say(format!("Baking light probes: {total} probe(s)"));
        }
        if self.tracing() {
            self.trace.poll(up_to)?;
            return Ok(false);
        }
        let total = self.reflections.len();
        let i = self.staged.len();
        let Some((probe, resolution)) = self.reflections.get(i) else {
            return Ok(true);
        };
        let Some(renderer) = self.renderer.as_mut() else {
            return Ok(true);
        };
        let out_dir = out_dir(self.scene_path.as_deref())?;
        if probe.is_realtime() {
            self.staged.skip(&out_dir);
            return Ok(self.staged.len() >= total);
        }
        say(format!("Baking reflection probe {} of {total}", i + 1));
        let baked = renderer.bake_reflection(scene, probe, *resolution);
        self.staged.write(&out_dir, &baked)?;
        Ok(self.staged.len() >= total)
    }

    pub fn commit(&mut self, scene: &mut Scene) -> Result<(), String> {
        self.refuse_changed(scene)?;
        if self.stage() != Stage::Done {
            return Err("the probe bake has not finished".into());
        }
        let light = (self.trace.light()).ok_or("the light-probe bake has not finished")?;
        write_light(&mut self.light, light);
        if self.report.ran_reflection_bake {
            self.commit_reflections(scene)?;
        }
        scene.probes = self.light.clone();
        self.times.note(Stage::Done);
        if let Some(path) = self.scene_path.as_deref() {
            let ran = self.report.ran_reflection_bake;
            super::report::probes::keep_both(scene, path, &self.times, ran);
        }
        Ok(())
    }

    fn commit_reflections(&mut self, scene: &mut Scene) -> Result<(), String> {
        let mut reflections = self.planned.clone();
        for (i, &from) in self.kept.iter().enumerate() {
            // The live probe, so an edit the cube is not baked from (a box) survives.
            let live = scene.reflection_probes.probes.get(from).cloned();
            reflections.probes[i] = live.ok_or(PROBES_CHANGED)?;
        }
        self.staged.commit(&mut reflections)?;
        if let Some(path) = self.scene_path.as_deref() {
            prune_stale(&reflection_dir(path), self.staged.len())?;
        }
        scene.replace_reflection_probes(reflections);
        Ok(())
    }

    fn refuse_changed(&self, scene: &Scene) -> Result<(), String> {
        match self.was.changed(scene) {
            true => Err(PROBES_CHANGED.into()),
            false => Ok(()),
        }
    }

    /// The light probes still trace: a frame can only wait.
    pub fn tracing(&self) -> bool {
        self.trace.light().is_none()
    }

    pub fn stage(&self) -> Stage {
        let total = self.reflections.len();
        if self.tracing() {
            let (done, total) = self.trace.counts();
            Stage::Light { done, total }
        } else if self.staged.len() < total && self.renderer.is_some() {
            Stage::Reflection {
                done: self.staged.len(),
                total,
            }
        } else {
            Stage::Done
        }
    }

    pub fn report(&self) -> LightingBakeReport {
        self.report
    }
}

#[cfg(test)]
mod realtime_tests;
#[cfg(test)]
mod snapshot_tests;
#[cfg(test)]
mod staged_tests;
#[cfg(test)]
mod staging_gpu_tests;
#[cfg(test)]
mod staging_tests;
#[cfg(test)]
mod tests;
