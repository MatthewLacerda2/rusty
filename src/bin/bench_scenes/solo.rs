//! What `bench-scenes`' one-job children do (`src/bin/bench_scenes.rs`): load a
//! scene and keep the load, run the editor round on it, import a cache-cleared
//! copy, or profile it, each in this process, its result kept for the parent.

use std::path::Path;
use std::process::exit;

use rusty::dev::bench::scenes::{self, import, profile};
use rusty::render::rays::probe::{measure, Clock, Measure};
use rusty::render::rays::Path as RayPath;
use rusty::render::RenderSwitch;

use super::{fail, open, Run};

/// Load `scene` in this process and keep the load at `file`.
pub fn load_one(run: &Run, scene: &str, file: &Path) {
    let opened = open(run, &run.project, "the project");
    let scratch = file.parent().unwrap_or(Path::new("."));
    let loaded = scenes::load(scratch, &opened.root, scene, opened.settings, run.opts);
    let (_, load) = loaded.unwrap_or_else(|e| fail(&format!("{scene}: load failed: {e}")));
    scenes::load::write(file, &load).unwrap_or_else(|e| fail(&e));
}

/// `make level-change`: each scene loaded over itself in Play, its rows alone.
pub fn level_changes_all(run: &Run, names: &[String]) {
    use rusty::shell::editor::capture::bench;
    for scene in names {
        let mut game = editor_world(run, scene);
        let opts = round(run, run.out.join("level-change.save"));
        let rows = bench::level::rows(&mut game, &opts);
        let rows = rows.unwrap_or_else(|e| fail(&format!("{scene}: {e}")));
        let report = scenes::SceneReport {
            scene: scene.clone(),
            size: run.opts.size,
            rows,
            ..Default::default()
        };
        println!("{}", report.render(None));
    }
}

/// Run the editor round on `scene` in this process and keep it at `file`.
pub fn editor_one(run: &Run, scene: &str, file: &Path) {
    use rusty::shell::editor::capture::bench;
    let mut game = editor_world(run, scene);
    let opts = round(run, file.with_extension("save"));
    let round = bench::round(&mut game, &opts);
    match round.unwrap_or_else(|e| fail(&format!("{scene}: editor round: {e}"))) {
        Some(round) => scenes::editor::write(file, &round).unwrap_or_else(|e| fail(&e)),
        None => eprintln!("bench-scenes: {scene}: no adapter: no editor round"),
    }
}

fn editor_world(run: &Run, scene: &str) -> rusty::app::GameWorld {
    let opened = open(run, &run.project, "the project");
    let path = opened.root.join(format!("assets/scenes/{scene}.scene"));
    let world = rusty::shell::editor::capture::bench::editor_world(
        &path.to_string_lossy(),
        opened.settings,
    );
    world.unwrap_or_else(|e| fail(&format!("{scene}: editor round: {e}")))
}

fn round(run: &Run, save_dir: std::path::PathBuf) -> rusty::shell::editor::capture::bench::Round {
    rusty::shell::editor::capture::bench::Round {
        size: run.opts.size,
        warmup: run.opts.warmup,
        frames: run.opts.frames,
        runs: run.opts.runs,
        level_changes: scenes::level::LEVEL_CHANGES,
        warm: run.opts.warm,
        switches: run.opts.switches,
        save_dir,
    }
}

/// Import the project (a cache-cleared copy), load `scene`, and write both's ms to `file`.
pub fn import_one(run: &Run, scene: &str, file: &Path) {
    let opened = open(run, &run.project, "the copy");
    let scratch = file.parent().unwrap_or(Path::new("."));
    eprintln!("{}", rusty::asset::import::notice(&opened.root));
    let imported = import::import().unwrap_or_else(|e| fail(&format!("import failed: {e}")));
    let loaded = scenes::load(scratch, &opened.root, scene, opened.settings, run.opts);
    let ms = loaded.map_or_else(
        |e| fail(&format!("{scene}: cold load failed: {e}")),
        |l| imported + l.1.total_ms(),
    );
    // lint: allow(asset-write) a number handed to the parent process, deleted after
    let wrote = std::fs::write(file, ms.to_string());
    wrote.unwrap_or_else(|e| fail(&e.to_string()));
}

/// Profile `scene` in this process.
pub fn profile_one(run: &Run, scene: &str) {
    let profiler = profile::find(std::env::var_os("PATH").as_deref()).unwrap_or_else(|e| fail(&e));
    let opened = open(run, &run.project, "the project");
    let at = (opened.root.as_path(), scene);
    if let Err(e) = profile::run(&profiler, at, opened.settings, &run.out, run.opts) {
        eprintln!("bench-scenes: {scene}: profile: {e}");
        exit(1);
    }
}

/// `make ray-scene`: each scene's ray-traced tree, on each path.
pub fn rays_all(run: &Run, names: &[String]) {
    println!(
        "scene | path | triangles | instances | meshes | GPU MiB | build ms | output | trace ms | Mrays/s | clock | hit px | instances/ray | nodes/ray | triangles/ray"
    );
    for scene in names {
        let opened = open(run, &run.project, "the project");
        let loaded = scenes::load(&run.out, &opened.root, scene, opened.settings, run.opts);
        let (mut harness, _) =
            loaded.unwrap_or_else(|e| fail(&format!("{scene}: load failed: {e}")));
        let world = std::rc::Rc::clone(&harness.world);
        let world = world.borrow();
        let (camera, edit) = (world.main_view(), world.scene().borrow());
        let Some(r) = harness.renderer() else {
            fail("no GPU adapter")
        };
        let mut switches = run.opts.switches;
        for on in [false, true] {
            switches.set(RenderSwitch::HardwareRays, on);
            r.set_switches(switches);
            let Some(m) = measure(r, &edit, &camera, (1920, 1080)) else {
                fail(&format!("{scene}: the renderer holds no extract of it"))
            };
            if on && m.path == RayPath::Shader {
                break;
            }
            print_rays(scene, &m);
        }
    }
}

fn print_rays(scene: &str, m: &Measure) {
    let mib = m.gpu_bytes as f64 / f64::from(1 << 20);
    let clock = match m.clock {
        Clock::Gpu => "GPU timestamps",
        Clock::Wall => "wall (no timestamps)",
    };
    let path = match m.path {
        RayPath::Shader => "shader",
        RayPath::Hardware => "hardware",
    };
    let c = m.per_ray;
    for (output, ms) in [("lean 4 B/px", m.lean_ms), ("full hit 32 B/px", m.full_ms)] {
        let mrays = m.rays_per_second(ms) / 1e6;
        println!(
            "{scene} | {path} | {} | {} | {} | {mib:.1} | {:.1} | {output} | {ms:.2} | {mrays:.0} | {clock} | {} | {:.2} | {:.1} | {:.1}",
            m.triangles, m.instances, m.meshes, m.build_ms, m.hit_pixels, c.instances, c.nodes, c.tris
        );
    }
}
