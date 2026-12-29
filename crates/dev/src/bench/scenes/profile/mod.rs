pub mod counts;
pub mod folded;
pub mod perf;
pub mod trust;
pub mod window;

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use rusty_core::project::ProjectSettings;

use super::super::super::harness::Harness;
use super::measure;
use super::views::Viewpoint;
use super::{load, views, Options};
use counts::Counts;
use folded::Folded;
use trust::Tally;
use window::Window;

/// `perf`, found on `PATH`.
#[derive(Clone, Debug, PartialEq)]
pub struct Profiler(PathBuf);

pub fn find(path: Option<&OsStr>) -> Result<Profiler, String> {
    let on_path = |name: &str| {
        let dirs = path.map(std::env::split_paths).into_iter().flatten();
        dirs.map(|d| d.join(name)).find(|p| p.is_file())
    };
    on_path("perf").map(Profiler).ok_or_else(|| {
        "PROFILE=1 needs `perf`, which is not on PATH: install it (Debian: linux-perf; \
         Ubuntu: linux-tools-generic and linux-tools-$(uname -r); Fedora and Arch: perf)"
            .to_string()
    })
}

pub fn probe(profiler: &Profiler, scratch: &Path) -> Result<(), String> {
    std::fs::create_dir_all(scratch).map_err(|e| e.to_string())?;
    let stopped = profiler.start(scratch).map(|r| drop(r.stop(&[], "")));
    let _ = std::fs::remove_dir_all(scratch);
    stopped
}

impl Profiler {
    fn start(&self, scratch: &Path) -> Result<perf::Recording, String> {
        perf::start(&self.0, &scratch.join("perf.data"))
    }
}

pub fn run(
    profiler: &Profiler,
    (root, scene): (&Path, &str),
    settings: ProjectSettings,
    out_dir: &Path,
    opts: Options,
) -> Result<PathBuf, String> {
    let (mut harness, loaded) = load(out_dir, root, scene, settings, opts)?;
    let picked = {
        let world = harness.world.borrow();
        let scene = world.scene().borrow();
        let nav = world.resources.nav.borrow();
        views::pick_from(&scene, &nav, loaded.cameras)
    };
    let scratch = out_dir.join(format!("{scene}.profiling"));
    std::fs::create_dir_all(&scratch).map_err(|e| e.to_string())?;
    let recorded = record(profiler, &mut harness, &picked.views, &scratch, opts);
    let _ = std::fs::remove_dir_all(&scratch);
    let Recorded {
        stacks,
        tally,
        counts,
        frames,
        windows,
        event,
    } = recorded?;
    let measured = window::seconds(&windows);
    let mut head = format!(
        "bench-scenes profile: {scene} — {} samples over {} viewpoints x {} frames, \
         {measured:.1} s measured ({}{event})",
        tally.samples,
        picked.views.len(),
        opts.frames,
        "perf",
    );
    let expected = measured * f64::from(perf::HZ);
    let refused = trust::refusal(&tally, expected);
    let tables = tables_path(out_dir, scene);
    let folded = out_dir.join(format!("{scene}.folded"));
    let write = |path: &Path, text: String| {
        // lint: allow(asset-write) a bench profile, not read by a path-keyed cache
        std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
    };
    if let Some(refused) = refused {
        head = format!("{head}\n{refused}");
        write(&tables, format!("{head}\n"))?;
        // A stale flame graph from an earlier run would read as this one's.
        let _ = std::fs::remove_file(&folded);
        println!("{head}\n  {}", tables.display());
        return Ok(tables);
    }
    head = format!("{head}\nwhere the samples landed: {}", tally.images_line());
    for warning in &tally.warnings {
        head = format!("{head}\nwarning: {warning}");
    }
    head = format!("{head}\n{}", counts.summary(frames).trim_end());
    let report = stacks.tables(&head) + &counts.table(&stacks);
    write(&tables, report)?;
    write(&folded, stacks.text())?;
    println!("{head}\n  {}", tables.display());
    Ok(tables)
}

pub fn tables_path(out_dir: &Path, scene: &str) -> PathBuf {
    out_dir.join(format!("{scene}.profile.txt"))
}

pub fn refusals<'a>(out_dir: &Path, scenes: impl Iterator<Item = &'a String>) -> Option<String> {
    let refused = |scene: &String| {
        let text = std::fs::read_to_string(tables_path(out_dir, scene)).ok()?;
        trust::refusal_gist(&text).map(|why| format!("\n  {scene}: {why}"))
    };
    let lines: String = scenes.filter_map(refused).collect();
    (!lines.is_empty()).then(|| format!("profile not to be trusted (see its .profile.txt):{lines}"))
}

/// Cargo puts a profile's binaries in a folder named after it.
pub fn on_profiling_build() -> bool {
    let exe = std::env::current_exe().unwrap_or_default();
    exe.parent().and_then(Path::file_name) == Some(OsStr::new("profiling"))
}

struct Recorded {
    stacks: Folded,
    tally: Tally,
    counts: Counts,
    /// Frames measured, over every viewpoint.
    frames: u32,
    windows: Vec<Window>,
    event: String,
}

impl Recorded {
    fn keep(&mut self, r: perf::Recording, windows: &[Window], own: &str) -> Result<(), String> {
        self.event = format!(", {}", r.event);
        let (folded, tally, counts) = r.stop(windows, own)?;
        self.counts = counts;
        self.stacks.merge(folded);
        self.tally.merge(tally);
        Ok(())
    }
}

fn record(
    profiler: &Profiler,
    harness: &mut Harness,
    views: &[Viewpoint],
    scratch: &Path,
    opts: Options,
) -> Result<Recorded, String> {
    let own = trust::own_image();
    let mut out = Recorded {
        stacks: Folded::default(),
        tally: Tally::default(),
        counts: Counts::default(),
        frames: 0,
        windows: Vec::new(),
        event: String::new(),
    };
    // One recording over every viewpoint, each cut out of it by time.
    let recording = profiler.start(scratch)?;
    for viewpoint in views {
        let mut start = 0;
        let mut started = || start = window::now();
        let (report, _) = measure::one_with(harness, None, viewpoint, opts, &mut started);
        out.frames += report.frames;
        out.windows.push(Window {
            start,
            end: window::now(),
        });
    }
    let windows = out.windows.clone();
    out.keep(recording, &windows, &own)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_profiler_on_path_is_an_error_naming_what_to_install() {
        let empty = rusty_test_support::temp::dir().join(format!("nopath_{}", std::process::id()));
        std::fs::create_dir_all(&empty).unwrap();
        let err = find(Some(empty.as_os_str())).unwrap_err();
        assert!(err.contains("linux-perf"), "{err}");
        assert!(find(None).is_err(), "no PATH at all");
    }
}
