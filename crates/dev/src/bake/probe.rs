//! The light probes' half of a probe bake: traced on worker threads from a copy of the static
//! scene, whatever runs it.

use std::sync::{mpsc, Arc};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use super::lightmap::logged::watch;
use super::paint::painted;
use super::progress::{BakeLog, Progress, Step};
use super::report::{self, probes::Timeline};
use super::steps::Stage;
use glam::Vec3;
use rusty_lighting::lightmap::{bake_probes, BakeProgress, ProbeLight, UnreadScene};
use rusty_lighting::placement::FitScene;
use rusty_lighting::texture_reads::MAP_READS;
use rusty_render::Renderer;
use rusty_scene::lighting::probe::ProbeVolume;
use rusty_scene::lighting::settings::BakeSettings;
use rusty_scene::Scene;

const PANICKED: &str = "the light-probe bake worker panicked";

/// Everything the trace reads but the pixels of the scene's maps, which `run` decodes.
struct Work {
    input: UnreadScene,
    settings: BakeSettings,
    positions: Vec<Vec3>,
}

impl Work {
    fn of(scene: &Scene, volume: &ProbeVolume, lent: Option<&mut Renderer>) -> Self {
        Self {
            input: painted(scene, UnreadScene::for_probes(scene), lent),
            settings: scene.lighting_settings.lightmaps.sanitized(),
            positions: volume.probes().iter().map(|p| p.position).collect(),
        }
    }

    fn run(self, progress: &BakeProgress) -> Option<Vec<ProbeLight>> {
        let input = self.input.read(MAP_READS, progress)?;
        bake_probes(&input, &self.settings, &self.positions, progress)
    }
}

pub(super) fn write_light(volume: &mut ProbeVolume, light: &[ProbeLight]) {
    for (probe, lit) in volume.probes_mut().iter_mut().zip(light) {
        (probe.sh, probe.occlusion) = (lit.sh, lit.occlusion);
    }
}

pub fn bake_scene_probes(scene: &mut Scene, log: &mut BakeLog) -> Result<(), String> {
    bake_scene_probes_at(scene, None, log)
}

pub fn bake_scene_probes_at(
    scene: &mut Scene,
    scene_path: Option<&str>,
    log: &mut BakeLog,
) -> Result<(), String> {
    let total = scene.probes.probes().len();
    if total == 0 {
        return Ok(());
    }
    let mut times = Timeline::default();
    times.note(Stage::Light { done: 0, total });
    let work = Work::of(scene, &scene.probes, None);
    let run = |(p, _): &Counted| work.run(p).ok_or_else(|| "never cancelled".to_string());
    let light = watch(&(BakeProgress::default(), total as u64), read, log, run)?;
    write_light(&mut scene.probes, &light);
    times.note(Stage::Done);
    log.finish();
    if let Some(path) = scene_path {
        let print = report::probes::scene_fingerprint(scene);
        let mut stages = times.stages().0;
        let level = stages.time(report::fit::FIT_LEVEL, || FitScene::of(scene));
        let report = report::probes::report(scene, &mut stages, print, &level);
        report::keep(path, report);
    }
    Ok(())
}

/// The trace's progress, and the probes it is over: known before it starts.
type Counted = (BakeProgress, u64);

fn read((progress, total): &Counted) -> Progress {
    Progress {
        step: Step::LightProbes,
        done: progress.done(),
        total: *total,
        meshes: None,
    }
}

/// The trace in the background. Dropped, it is cancelled and waited for: at most one map
/// decoded, or one probe a worker.
pub(super) struct ProbeTrace {
    progress: Arc<BakeProgress>,
    total: usize,
    worker: Option<JoinHandle<()>>,
    result: mpsc::Receiver<Vec<ProbeLight>>,
    light: Option<Vec<ProbeLight>>,
}

impl ProbeTrace {
    pub(super) fn start(
        scene: &Scene,
        volume: &ProbeVolume,
        lent: Option<&mut Renderer>,
    ) -> Result<Self, String> {
        let total = volume.probes().len();
        let progress = Arc::new(BakeProgress::default());
        let (sent, result) = mpsc::channel();
        let mut trace = Self {
            progress: Arc::clone(&progress),
            total,
            worker: None,
            result,
            light: None,
        };
        if total == 0 {
            trace.light = Some(Vec::new());
            return Ok(trace);
        }
        let work = Work::of(scene, volume, lent);
        let run = move || {
            if let Some(light) = work.run(&progress) {
                let _ = sent.send(light);
            }
        };
        let worker = thread::Builder::new().name("light-probe-bake".into());
        trace.worker =
            Some((worker.spawn(run)).map_err(|e| format!("start the light-probe bake: {e}"))?);
        Ok(trace)
    }

    /// Whether the light is in, waiting for it `up_to` this long.
    pub(super) fn poll(&mut self, up_to: Duration) -> Result<bool, String> {
        if self.light.is_none() {
            match self.result.recv_timeout(up_to) {
                Ok(light) => self.light = Some(light),
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => return Err(PANICKED.into()),
            }
        }
        Ok(self.light.is_some())
    }

    pub(super) fn light(&self) -> Option<&[ProbeLight]> {
        self.light.as_deref()
    }

    pub(super) fn counts(&self) -> (usize, usize) {
        (self.progress.done() as usize, self.total)
    }
}

impl Drop for ProbeTrace {
    fn drop(&mut self) {
        self.progress.cancel();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

#[cfg(test)]
#[path = "probe_tests.rs"]
mod probe_tests;

#[cfg(test)]
#[path = "probe_maps_tests.rs"]
mod probe_maps_tests;
