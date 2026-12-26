use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::{generate, tree, Game, Params, SHOTS};
use crate::harness::Harness;
use crate::scenario::{self, RunReport};
use rusty_core::project::{boot_scene, Access, Opened};
use rusty_scene::camera::screen_cameras;
use rusty_scene::Scene;

fn test_dir(out: &Path) -> PathBuf {
    out.join("cache").join("test")
}

#[derive(Debug, Default)]
pub struct Report {
    pub lines: Vec<String>,
    pub passed: bool,
}

impl Report {
    fn step(&mut self, ok: bool, line: String) {
        self.passed &= ok;
        self.lines
            .push(format!("{} {line}", if ok { "ok  " } else { "FAIL" }));
    }

    /// What failed goes under its line: CI keeps no `results.json`.
    fn run(&mut self, run: &RunReport, what: &str) {
        let results = run.results_path.display();
        self.step(run.passed, format!("{what} ({results})"));
        let failures = run.failures.iter().flat_map(|f| f.lines());
        self.lines.extend(failures.map(|f| format!("       {f}")));
    }
}

pub fn check(game: &Game, out: &Path, params: &Params) -> Result<Report, String> {
    let out = std::path::absolute(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let mut report = Report {
        passed: true,
        ..Report::default()
    };
    report.step(
        deterministic(game, &out, params)?,
        "generating twice writes the same files".into(),
    );
    let opened = rusty_core::project::open(&out, Access::Run)?;
    let scene = startup_scene(&opened)?;
    for path in scenarios(&out)? {
        let stem = path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let dir = test_dir(&out).join(&stem);
        let run = scenario::run(
            &path,
            &dir,
            &scene,
            opened.settings.clone(),
            Default::default(),
        )?;
        report.run(&run, &format!("scenario {stem}"));
        replays(&run.demos, &dir, &stem, &mut report)?;
    }
    if out.join(SHOTS).is_file() {
        shots(&out, &scene, &opened, &mut report)?;
    }
    Ok(report)
}

fn replays(demos: &[PathBuf], dir: &Path, stem: &str, report: &mut Report) -> Result<(), String> {
    for (i, demo) in demos.iter().enumerate() {
        let out = match i {
            0 => dir.join("replay"),
            _ => dir.join(format!("replay-{i}")),
        };
        let run = crate::demo::replay(demo, None, &out, Default::default())?;
        report.run(&run, &format!("scenario {stem}'s demo replays"));
    }
    Ok(())
}

/// Regenerates into the same path, the first moved aside: a project's own path is written
/// into some of its files.
fn deterministic(game: &Game, out: &Path, params: &Params) -> Result<bool, String> {
    generate(game, out, params)?;
    let first = tree::beside(out, "first")?;
    tree::remove(&first)?;
    // lint: allow(atomic-write) moves the first generation aside whole; it writes nothing
    std::fs::rename(out, &first).map_err(|e| format!("{}: {e}", out.display()))?;
    generate(game, out, params)?;
    let differ = compared_differences(&first, out)?;
    tree::remove(&first)?;
    for path in &differ {
        eprintln!(
            "[Game] {}: a second generation wrote other bytes",
            path.display()
        );
    }
    Ok(differ.is_empty())
}

fn compared_differences(first: &Path, second: &Path) -> Result<Vec<PathBuf>, String> {
    let mut differ = tree::differences(first, second)?;
    differ.retain(|rel| {
        !crate::bake::report::in_report_dir(rel) && !rusty_core::project::in_pipelines_folder(rel)
    });
    Ok(differ)
}

fn startup_scene(opened: &Opened) -> Result<String, String> {
    let startup = &opened.settings.build.startup_scene;
    let plan = boot_scene(&opened.root, startup, Access::Run)?;
    plan.scenes
        .into_iter()
        .next()
        .ok_or_else(|| "the project names no startup scene".into())
}

fn scenarios(out: &Path) -> Result<Vec<PathBuf>, String> {
    let dir = out.join("scenarios");
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Ok(Vec::new());
    };
    let mut found: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "lua"))
        .collect();
    found.sort();
    Ok(found)
}

const SHOTS_SCENARIO: &str = r#"
for _, shot in ipairs(dofile("shots.lua")) do
    local p, t = shot.position, shot.target
    local dx, dy, dz = t[1] - p[1], t[2] - p[2], t[3] - p[3]
    Camera.SetPosition(p[1], p[2], p[3])
    Camera.SetYaw(math.deg(math.atan(dz, dx)))
    Camera.SetPitch(math.deg(math.atan(dy, math.sqrt(dx * dx + dz * dz))))
    Camera.ResetHistory()
    local path = "cache/test/shots/" .. shot.name .. ".png"
    local size = shot.size or {}
    if not Harness.Screenshot(path, { settle = 8, width = size[1], height = size[2] }) then
        Harness.Log("shot skipped (no GPU adapter): " .. shot.name)
    end
end
"#;

fn shots(out: &Path, scene: &str, opened: &Opened, report: &mut Report) -> Result<(), String> {
    let dir = test_dir(out).join("shots");
    let harness = Harness::in_user_workspace(&dir, scene, opened.settings.clone())?;
    let world = harness.world.borrow().scene().clone();
    let run = main_camera_alone(&world, || {
        scenario::run_code(harness, SHOTS_SCENARIO, SHOTS)
    })?;
    report.run(&run, "shots");
    let mut pngs: Vec<PathBuf> = std::fs::read_dir(&dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "png"))
        .collect();
    pngs.sort();
    for png in &pngs {
        let flat = one_colour(png)?;
        let verdict = if flat {
            "is all one colour"
        } else {
            "has an image"
        };
        report.step(!flat, format!("shot {} {verdict}", png.display()));
    }
    for (first, again) in same_bytes(&pngs)? {
        let (first, again) = (first.display(), again.display());
        report.step(
            false,
            format!("shots {first} and {again} are the same image"),
        );
    }
    Ok(())
}

/// Runs `shoot` with the main camera, which the shots move, as the only screen camera
/// on: any other would draw over it. The others are on again afterwards.
fn main_camera_alone<T>(scene: &RefCell<Scene>, shoot: impl FnOnce() -> T) -> T {
    let others: Vec<u32> = screen_cameras(&scene.borrow())
        .into_iter()
        .skip(1)
        .collect();
    switch_cameras(&mut scene.borrow_mut(), &others, false);
    let shot = shoot();
    switch_cameras(&mut scene.borrow_mut(), &others, true);
    shot
}

fn switch_cameras(scene: &mut Scene, ids: &[u32], on: bool) {
    for &id in ids {
        if let Some(mut camera) = scene.world.camera_mut(id) {
            camera.active = on;
        }
    }
}

/// Each file whose bytes an earlier one already has, after that earlier one.
fn same_bytes(files: &[PathBuf]) -> Result<Vec<(&Path, &Path)>, String> {
    let mut seen: BTreeMap<Vec<u8>, &Path> = BTreeMap::new();
    let mut same = Vec::new();
    for file in files {
        let bytes = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
        match seen.get(&bytes) {
            Some(first) => same.push((*first, file.as_path())),
            None => {
                seen.insert(bytes, file);
            }
        }
    }
    Ok(same)
}

fn one_colour(path: &Path) -> Result<bool, String> {
    let image = image::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let pixels = image.to_rgba8();
    let mut all = pixels.pixels();
    let first = all.next().copied();
    Ok(all.all(|p| Some(*p) == first))
}

#[cfg(test)]
#[path = "check_tests.rs"]
mod tests;
