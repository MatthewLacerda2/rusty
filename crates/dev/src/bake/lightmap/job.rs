use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use super::backend::{Plan, Ran};
use super::encoder::Encoder;
use super::fits::Held;
use super::measure::Measure;
use super::preview::Previews;
use super::scenes::{apply_scenes, encode_split, Targets};
use super::UNSAVED;
use super::{gather_bake_input, lightmap_receivers, warn_missing_uvs, EncodedPages};
use crate::bake::progress::{duration, eta, Progress, Step};
use rusty_lighting::lightmap::{
    bake_progressive, BakeProgress, BakeScene, BakeView, MaskChannels, Pass, PassSink,
};
use rusty_scene::lighting::bake_status::BakeAsk;
use rusty_scene::lighting::out_of_date::BakedInputs;
use rusty_scene::lighting::settings::BakeSettings;
use rusty_scene::Scene;

/// One `EncodedPages` per target scene, in its order.
pub(super) type Encoded = (
    Result<Option<(Vec<EncodedPages>, Duration, Duration, Ran)>, String>,
    BakeScene,
);

#[derive(Debug, PartialEq)]
pub enum BakeOutcome {
    /// Live entities wearing a lightmap from the new pages; one deleted mid-bake is not counted.
    Baked(usize),
    Cancelled,
    Failed(String),
}

pub struct LightmapBakeJob {
    progress: Arc<BakeProgress>,
    worker: Option<JoinHandle<Encoded>>,
    scene_path: String,
    targets: Targets,
    inputs: BakedInputs,
    static_meshes: usize,
    previews: Previews,
    /// When the first pass was seen done, and the texels traced by then, past its validity
    /// probes.
    paced_from: Option<(Instant, u64)>,
    measure: Measure,
    ran: Ran,
}

struct Work {
    input: BakeScene,
    settings: BakeSettings,
    plan: Plan,
    view: Option<BakeView>,
    encoder: Encoder,
    targets: Targets,
    taken: Taken,
    progress: Arc<BakeProgress>,
}

impl Work {
    fn run(self) -> Encoded {
        let (input, settings, mut encoder) = (self.input, self.settings, self.encoder);
        let (view, progress) = (self.view, &*self.progress);
        let started = Instant::now();
        let cpu =
            |sink: &mut dyn PassSink| bake_progressive(&input, &settings, progress, view, sink);
        let on = (view, &mut encoder as &mut dyn PassSink);
        let baked = self.plan.run((&input, &settings), progress, on, cpu);
        // Joins the preview writer, so no preview page lands after the bake.
        drop(encoder);
        let traced = Instant::now();
        let encode = |(maps, ran): (Option<_>, Ran)| {
            let Some(maps) = maps else {
                return Ok(None);
            };
            let split = encode_split(maps, &self.targets, settings.page(), progress)?;
            Ok(split.map(|pages| {
                let pages = pages.into_iter().map(|p| labelled(p, &self.taken));
                (pages.collect(), traced - started, traced.elapsed(), ran)
            }))
        };
        (baked.and_then(encode), input)
    }
}

impl LightmapBakeJob {
    /// Bakes every loaded scene, each written beside its own file; Generate Lighting, which
    /// starts it, refuses several scenes itself, as its probes and occlusion are one scene's.
    pub fn start(
        scene: &mut Scene,
        scene_path: Option<&str>,
        settings: BakeSettings,
        view: Option<BakeView>,
        ask: BakeAsk,
    ) -> Result<Self, String> {
        rusty_edit::scenes::refuse_several_in_play(scene, "the lightmap bake")?;
        let scene_path = scene_path.ok_or(UNSAVED)?.to_string();
        let targets = Targets::of(scene, &scene_path)?;
        super::spill::sweep(&scene_path);
        let started = Instant::now();
        let input = gather_bake_input(scene);
        let inputs = BakedInputs::of(scene, &settings);
        let plan = Plan::of(&input, &settings, ask, Held::Progressive)?;
        let ran = plan.ran().clone();
        rusty_render::return_large_frees();
        let (progress, measure) = Measure::start(&settings, started.elapsed(), &ran);
        let lights = rusty_lighting::lightmap::taken_lights(scene);
        let shadowmask = input.shadowmask.clone();
        let static_meshes = lightmap_receivers(&input);
        let progress = Arc::new(progress);
        let previews = Previews::new(&scene_path);
        let taken = (lights, shadowmask);
        let watch = Arc::clone(&progress);
        let work = Work {
            encoder: Encoder::start(&previews, settings.page(), taken.clone(), watch)?,
            view: view.filter(|_| settings.prioritize_view),
            targets: targets.clone(),
            progress: Arc::clone(&progress),
            input,
            settings,
            plan,
            taken,
        };
        let worker = thread::Builder::new()
            .name("lightmap-bake".into())
            .spawn(move || work.run())
            .map_err(|e| format!("start the bake: {e}"))?;
        Ok(Self {
            progress,
            worker: Some(worker),
            scene_path,
            targets,
            inputs,
            static_meshes,
            previews,
            paced_from: None,
            measure,
            ran,
        })
    }

    pub fn show_preview(&mut self, scene: &mut Scene) -> Option<Pass> {
        let restarted = |&(_, then): &(Instant, u64)| self.progress.done() < then;
        if self.paced_from.as_ref().is_some_and(restarted) {
            self.paced_from = None;
        }
        if self.paced_from.is_none() && self.passes().is_some_and(|p| p.done > 0) {
            self.paced_from = Some((Instant::now(), self.progress.done()));
        }
        let pass = self.previews.show(scene)?;
        log::info!("[LightmapBake] lightmaps {}", pass_line(pass, self.eta()));
        Some(pass)
    }

    pub fn restore(&mut self, scene: &mut Scene) {
        self.previews.restore(scene);
    }

    pub fn passes(&self) -> Option<Pass> {
        self.progress.passes()
    }

    pub fn eta(&self) -> Option<Duration> {
        let (at, then) = self.paced_from?;
        let (done, total) = self.progress();
        let now = Progress {
            step: Step::Lightmaps,
            done,
            total,
            meshes: None,
        };
        eta((Duration::ZERO, then), at.elapsed(), &now)
    }

    pub fn progress(&self) -> (u64, u64) {
        (self.progress.done(), self.progress.total())
    }

    pub fn pages(&self) -> Option<(u64, u64)> {
        self.progress.pages()
    }

    pub fn fraction(&self) -> f32 {
        let (done, total) = self.pages().unwrap_or_else(|| self.progress());
        if total == 0 {
            0.0
        } else {
            (done as f64 / total as f64) as f32
        }
    }

    pub fn cancel(&self) {
        self.progress.cancel();
    }

    pub fn is_cancelled(&self) -> bool {
        self.progress.is_cancelled()
    }

    /// What it runs on; once `Baked`, ran on.
    pub fn ran(&self) -> &Ran {
        &self.ran
    }

    pub fn scene_path(&self) -> &str {
        &self.scene_path
    }

    pub fn is_finished(&self) -> bool {
        self.worker.as_ref().is_none_or(|w| w.is_finished())
    }

    pub(super) fn into_worker(mut self) -> Option<JoinHandle<Encoded>> {
        self.worker.take()
    }

    #[cfg(test)]
    pub(super) fn watch_worker(&self) -> std::sync::Weak<BakeProgress> {
        Arc::downgrade(&self.progress)
    }

    pub fn poll(&mut self, scene: &mut Scene) -> Option<BakeOutcome> {
        if !self.worker.as_ref()?.is_finished() {
            return None;
        }
        let joined = self.worker.take()?.join();
        Some(match joined {
            Ok((Ok(Some(_)), _)) if self.progress.is_cancelled() => BakeOutcome::Cancelled,
            Ok((Ok(Some((pages, trace, encode, ran))), input)) => {
                self.ran = ran.clone();
                warn_missing_uvs(self.static_meshes, pages.iter().map(|p| p.maps).sum());
                let entries = pages.iter().flat_map(|p| &p.entries);
                let live = entries.filter(|e| scene.world.contains(e.entity)).count();
                let writing = Instant::now();
                match apply_scenes(scene, &self.targets, &pages, &self.inputs) {
                    Ok(_) => {
                        let times = [trace, encode, writing.elapsed()];
                        let at = (&*scene, self.scene_path.as_str());
                        self.measure.keep(at, &input, &pages[0], (times, ran));
                        BakeOutcome::Baked(live)
                    }
                    Err(e) => BakeOutcome::Failed(e),
                }
            }
            Ok((Ok(None), _)) => BakeOutcome::Cancelled,
            Ok((Err(e), _)) => BakeOutcome::Failed(e),
            Err(_) => BakeOutcome::Failed("the bake worker panicked".into()),
        })
        .inspect(|outcome| {
            if !matches!(outcome, BakeOutcome::Baked(_)) {
                self.previews.restore(scene);
            }
        })
    }
}

/// Waits: a process ending under a worker in the GPU driver crashes.
impl Drop for LightmapBakeJob {
    fn drop(&mut self) {
        self.progress.cancel();
        self.previews.clear();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

pub(super) type Taken = (rusty_lighting::lightmap::TakenLights, MaskChannels);

pub(super) fn labelled(pages: EncodedPages, (lights, shadowmask): &Taken) -> EncodedPages {
    EncodedPages {
        lights: lights.clone(),
        shadowmask: shadowmask.clone(),
        ..pages
    }
}

pub fn pass_line(pass: Pass, eta: Option<Duration>) -> String {
    if pass.done == 0 {
        return "first pass".into();
    }
    let left = eta.map_or(String::new(), |t| format!(", ~{} left", duration(t)));
    let view = match pass.view > pass.samples {
        true => format!(", {} in view", pass.view),
        false => String::new(),
    };
    format!(
        "pass {}/{} ({}/{} samples{view}){left}",
        pass.done, pass.passes, pass.samples, pass.target
    )
}
