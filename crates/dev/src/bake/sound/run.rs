use std::thread::{self, JoinHandle};
use std::time::Instant;

use super::{Found, SoundInput};
use crate::bake::report::{self, Stages};
use rusty_acoustics::{Settings, SoundPaths};
use rusty_lighting::placement::spaces::CELL;
use rusty_navigation::NavigationGraph;
use rusty_scene::sound_paths::{path_of, save};
use rusty_scene::Scene;

pub const UNSAVED: &str = "save the scene before baking its sound paths";
const IN_PLAY: &str = "sound paths cannot be baked during Play: stop Play first";

type Baked = Option<(SoundPaths, Found)>;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SoundReport {
    pub zones: usize,
    pub openings: usize,
    pub points: usize,
    pub links: usize,
    pub bytes: u64,
    pub ms: u64,
    /// Metres.
    pub cell: f32,
    pub found: Found,
}

impl SoundReport {
    fn of(paths: &SoundPaths, found: Found) -> Self {
        Self {
            zones: paths.zones.len(),
            openings: paths.openings.len(),
            points: paths.points(),
            links: paths.links(),
            bytes: 0,
            ms: 0,
            cell: paths.from.cell,
            found,
        }
    }

    pub fn summary(&self) -> String {
        if self.zones == 0 {
            return "Baked sound paths: no static collider, so there is no zone and no file".into();
        }
        let mut line = format!(
            "Baked sound paths: {} zone(s), {} opening(s), {} point(s), {} link(s) ({} KiB, {} ms)",
            self.zones,
            self.openings,
            self.points,
            self.links,
            self.bytes.div_ceil(1024),
            self.ms
        );
        if !self.found.walked {
            line.push_str(
                "; no navmesh floor says where one can stand, so all the air near a surface is \
                 kept: Navigation.Bake() first keeps only what is reached",
            );
        }
        if self.found.sealed > 0 && self.zones > 1 {
            line.push_str(&format!("; {} zone(s) open to no other", self.found.sealed));
        }
        if self.cell > CELL * 1.01 {
            line.push_str(&format!(
                "; the level is too large for {CELL} m cells and was cut in {:.2} m ones, so an \
                 opening under {:.1} m may be missed: bake it in pieces (Editor.SplitScene)",
                self.cell,
                self.cell * 3.0
            ));
        }
        line
    }
}

/// A bake on a thread of its own, for the editor.
pub struct SoundBakeJob {
    worker: Option<JoinHandle<Baked>>,
    started: Instant,
}

impl SoundBakeJob {
    /// As the last bake was asked.
    pub fn start(scene: &Scene, nav: Option<&NavigationGraph>) -> Result<Self, String> {
        let input = SoundInput::gather(scene, nav, last_asked(scene));
        let worker = thread::Builder::new()
            .name("sound-paths-bake".into())
            .spawn(move || input.bake())
            .map_err(|e| format!("start the sound paths' bake: {e}"))?;
        Ok(Self {
            worker: Some(worker),
            started: Instant::now(),
        })
    }

    /// Writes the paths beside the scene once they are baked.
    pub fn poll(&mut self, scene: &mut Scene, path: &str) -> Option<Result<SoundReport, String>> {
        if !self.worker.as_ref()?.is_finished() {
            return None;
        }
        let baked = match self.worker.take()?.join() {
            Ok(baked) => baked,
            Err(_) => return Some(Err("the sound paths' bake panicked".into())),
        };
        Some(keep(scene, path, baked, self.started))
    }
}

/// The settings its last bake had, else the defaults.
pub fn last_asked(scene: &Scene) -> Settings {
    (scene.sound_paths.as_ref()).map_or_else(Settings::default, |p| p.from.settings)
}

/// Whether Generate Lighting owes the scene new ones: it has some, and what they were baked
/// from has changed.
pub fn stale(scene: &Scene, nav: Option<&NavigationGraph>) -> bool {
    let Some(paths) = &scene.sound_paths else {
        return false;
    };
    let walked = nav.is_some_and(|n| n.is_current_for(scene));
    walked != (paths.from.floor != 0) || scene.sound_paths_out_of_date().is_some()
}

/// `None` where nothing is owed.
pub fn rebake(
    scene: &mut Scene,
    path: &str,
    nav: Option<&NavigationGraph>,
) -> Result<Option<SoundReport>, String> {
    if !stale(scene, nav) {
        return Ok(None);
    }
    let settings = last_asked(scene);
    bake_sound_paths(scene, Some(path), nav, settings).map(Some)
}

pub fn bake_sound_paths(
    scene: &mut Scene,
    path: Option<&str>,
    nav: Option<&NavigationGraph>,
    settings: Settings,
) -> Result<SoundReport, String> {
    if scene.is_playing() {
        return Err(IN_PLAY.into());
    }
    crate::bake::generate_lighting::refuse_while_baking(scene)?;
    rusty_edit::scenes::refuse_several_loaded(scene, "Audio.BakePaths")?;
    let path = path.ok_or(UNSAVED)?;
    let started = Instant::now();
    let baked = SoundInput::gather(scene, nav, settings).bake();
    keep(scene, path, baked, started)
}

fn keep(
    scene: &mut Scene,
    path: &str,
    baked: Baked,
    started: Instant,
) -> Result<SoundReport, String> {
    let mut stages = Stages::start();
    stages.push("bake", started.elapsed());
    let (paths, found) = baked.map_or((None, Found::default()), |(p, f)| (Some(p), f));
    let mut out = (paths.as_ref()).map_or_else(Default::default, |p| SoundReport::of(p, found));
    scene.put_baked_sound_paths(paths);
    save(scene, path)?;
    stages.lap("write");
    out.bytes = report::bytes_under(&path_of(path));
    out.ms = started.elapsed().as_millis() as u64;
    report::keep(path, report::sound::report(scene, &out, &stages));
    Ok(out)
}
