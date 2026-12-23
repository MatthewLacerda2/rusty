//! stored-format: `<out>/<project>-<hash>/walk/<scene>.json`, a walk's report, as `report`'s
//!
//! `bench-scenes --walk <ticks>`: rows over the project's own flythrough, from Play's camera,
//! instead of the fixed viewpoints. Memory and entity rows are the walk's, not the load's.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use rusty_core::project::ProjectSettings;
use rusty_render::ClockProbe;

use super::super::super::harness::Harness;
use super::super::{clock, measure_watched, Samples};
use super::{fold, load, mb, notes, publish, report, Extra, Options, SceneReport};

pub const WALK_SCRIPT: &str = "assets/scripts/walk.lua";
/// Ticks before the walk moves: `walk.lua`'s `START`.
const STAND: u32 = 120;
/// Ticks between GPU memory reads, besides each change.
const GPU_EVERY: u32 = 60;

pub fn bench(
    root: &Path,
    scene: &str,
    settings: ProjectSettings,
    out_dir: &Path,
    opts: Options,
    extra: &Extra,
) -> Result<SceneReport, String> {
    if !root.join(WALK_SCRIPT).is_file() {
        return Err(format!(
            "--walk needs {WALK_SCRIPT}, the project's flythrough"
        ));
    }
    let (mut harness, _) = load(out_dir, root, scene, settings, opts)?;
    attach(&harness);
    // The load stepped one tick.
    for _ in 1..STAND {
        harness.step(1);
        harness.render_frame();
    }
    let reset = crate::memory::reset_rss_peak();
    let mut report = walk(&mut harness, opts.frames);
    report.scene = scene.to_string();
    report.size = opts.size;
    report.set.clone_from(&extra.set);
    if !reset {
        report
            .warnings
            .push("rss_peak_mb holds the load too: the system refused to reset it".into());
    }
    report
        .warnings
        .extend(notes::keep_console(&harness, out_dir, scene));
    let engine = rusty_core::project::engine_content::stamp();
    report.warnings.extend(engine.warning());
    report.engine = Some(engine);
    let out = out_dir.join("walk");
    let previous = match &extra.baseline {
        Some(dir) => report::read_walk_baseline(dir, &extra.key, scene),
        None => report::read(&out, scene),
    };
    publish(&mut report, previous, &out, extra)?;
    Ok(report)
}

/// The streamed city's boot entity carries the script; a one-scene city gets it here.
fn attach(harness: &Harness) {
    let world = harness.world.borrow();
    let mut scene = world.scene().borrow_mut();
    let has = scene.world.ids().iter().any(|&id| {
        let scripts = scene.world.scripts(id);
        scripts.is_some_and(|s| s.iter().any(|c| c.path == WALK_SCRIPT))
    });
    if !has {
        let id = scene.add_entity("Walk".into());
        rusty_edit::authoring::add_script(&mut scene.world, id, WALK_SCRIPT, Default::default());
    }
}

#[derive(Default)]
struct Residency {
    loaded: BTreeSet<String>,
    most: usize,
    joined: usize,
    left: usize,
    change_ms: Option<f64>,
    split: Vec<(String, f64)>,
    /// Samples per row: one that grew ran.
    held: BTreeMap<String, usize>,
    changed: bool,
    gpu_mb: Option<f64>,
    ticks: u32,
}

impl Residency {
    fn watch(&mut self, harness: &mut Harness, samples: &mut Samples) {
        let (loaded, entities) = resident(harness);
        samples.push("entities_resident", entities as f64);
        self.most = self.most.max(entities);
        let joined = loaded.difference(&self.loaded).count();
        let left = self.loaded.difference(&loaded).count();
        self.joined += joined;
        self.left += left;
        let changed = joined + left > 0;
        let split = self.split_of(samples);
        if self.time(samples.values("wall_ms").last().copied(), changed) {
            self.split = split;
        }
        if changed || self.ticks.is_multiple_of(GPU_EVERY) {
            let gpu = harness
                .renderer()
                .and_then(|r| rusty_render::gpu_memory(&r.device));
            let gpu = gpu.map(|g| mb(g.bytes));
            self.gpu_mb = self.gpu_mb.into_iter().chain(gpu).reduce(f64::max);
        }
        self.ticks += 1;
        self.loaded = loaded;
    }

    /// The frame that changed the World and the one after it, which pays for what it
    /// brought or took.
    fn time(&mut self, wall: Option<f64>, changed: bool) -> bool {
        let counts = std::mem::replace(&mut self.changed, changed) || changed;
        let wall = wall.filter(|&ms| counts && self.change_ms.is_none_or(|most| ms > most));
        self.change_ms = wall.or(self.change_ms);
        wall.is_some()
    }

    fn split_of(&mut self, samples: &Samples) -> Vec<(String, f64)> {
        let timed = |row: &&String| row.starts_with("cpu.") || row.starts_with("render.");
        let mut split = Vec::new();
        for row in samples.rows().filter(timed) {
            let values = samples.values(row);
            let before = self.held.insert(row.clone(), values.len());
            if let Some(&ms) = values.last().filter(|_| before != Some(values.len())) {
                split.push((row.clone(), ms));
            }
        }
        split
    }
}

fn resident(harness: &Harness) -> (BTreeSet<String>, usize) {
    let world = harness.world.borrow();
    let scene = world.scene().borrow();
    // The active scene is the base, listed only once another joins it.
    let active = scene.loaded.active_of_set();
    let handles = scene.loaded.handles().into_iter();
    let loaded = handles
        .filter(|&h| Some(h) != active)
        .filter_map(|h| scene.loaded.path_of(h).map(String::from))
        .collect();
    (loaded, scene.world.len())
}

pub(super) fn walk(harness: &mut Harness, ticks: u32) -> SceneReport {
    let probe = harness.renderer().and_then(|r| ClockProbe::new(r));
    let mut seen = Residency {
        loaded: resident(harness).0,
        ..Residency::default()
    };
    let (measured, samples) =
        measure_watched(harness, ticks, probe.as_ref(), &mut |_| {}, &mut |h, s| {
            seen.watch(h, s)
        });
    let mut report = SceneReport {
        frames: ticks,
        runs: 1,
        loads: 1,
        measured: measured.frames,
        warnings: clock::cpu_warnings(&samples),
        ..SceneReport::default()
    };
    super::push_host_memory(&mut report);
    let mut rows = fold::aggregate(&[("walk".to_string(), measured)]);
    rows.append(&mut report.rows);
    report.rows = rows;
    if let Some(r) = harness.renderer() {
        super::push_gpu_memory(&mut report, r);
    }
    for row in report.rows.iter_mut().filter(|r| r.metric == "gpu_mb") {
        let peak = seen.gpu_mb.unwrap_or(row.avg).max(row.avg);
        *row = report::Row::value("gpu_mb".into(), peak);
    }
    let worst = samples.values("wall_ms").iter().copied().reduce(f64::max);
    if let Some(ms) = worst {
        report.push_value("wall_ms_max", ms);
    }
    report.push_value("entities_resident_max", seen.most as f64);
    report.push_value("stream_joined", seen.joined as f64);
    report.push_value("stream_left", seen.left as f64);
    if let Some(ms) = seen.change_ms {
        report.push_value("stream_change_max_ms", ms);
    }
    for (row, ms) in &seen.split {
        report.push_value(&format!("stream_change.{row}"), *ms);
    }
    report
}

#[cfg(test)]
mod tests;
