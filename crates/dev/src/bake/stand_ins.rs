//! `Editor.BakeStandIns`: every piece of a streamed world baked to its stand-in and listed in
//! the manifest. Files are renamed into place once every piece has baked.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use rusty_lighting::lightmap::{BakeProgress, UnreadScene};
use rusty_lighting::stand_in::{atlas, geometry, StandInSettings};
use rusty_lighting::texture_reads::MAP_READS;
use rusty_render::Renderer;
use rusty_scene::streaming::stand_in::{stand_in_path, SUFFIX};
use rusty_scene::streaming::{StandIn, WorldManifest};
use rusty_scene::Scene;

use super::paint::painted_keeping;

const STAGED: &str = ".new";

/// Paths are read from `project` as `Streaming.Open` reads them. Returns the files written.
pub fn bake_stand_ins(
    project: &Path,
    manifest: &str,
    settings: &StandInSettings,
) -> Result<usize, String> {
    let mut world = WorldManifest::load_unbaked(project, manifest)?;
    let file = project.join(manifest);
    let folder = file.parent().unwrap_or(Path::new("")).to_path_buf();
    let mut staged = Vec::new();
    let baked = stage(&mut world, &folder, settings, &mut staged);
    let renamed = baked.and_then(|()| staged.iter().try_for_each(|path| publish(path)));
    if let Err(why) = renamed {
        staged.iter().for_each(|path| discard(&staging(path)));
        return Err(why);
    }
    // lint: allow(asset-write) a world manifest, read whole on load
    rusty_core::fs::write_atomic(&file, world.to_json()?.as_bytes())
        .map_err(|e| format!("{}: {e}", file.display()))?;
    remove_stale(&file, &folder, &world);
    if staged.is_empty() && !world.pieces.is_empty() {
        log::warn!(
            "[Streaming] {manifest}: no piece shows a Static mesh, so none has a stand-in: \
             mark the level's geometry with Scene.SetStatic, save and cut again"
        );
    }
    Ok(staged.len())
}

fn stage(
    world: &mut WorldManifest,
    folder: &Path,
    settings: &StandInSettings,
    staged: &mut Vec<PathBuf>,
) -> Result<(), String> {
    let mut renderer = None;
    for (index, piece) in world.pieces.iter_mut().enumerate() {
        let name = format!("piece {index} ({})", piece.scene);
        let source = folder.join(&piece.scene);
        let baked =
            bake_piece(&source, settings, &mut renderer).map_err(|e| format!("{name}: {e}"))?;
        let Some(stand_in) = baked else {
            continue;
        };
        let listed = stand_in_path(&piece.scene);
        let path = folder.join(&listed);
        // lint: allow(asset-write) a stand-in, read whole by the streamer alone
        stand_in.save(&staging(&path))?;
        staged.push(path);
        piece.stand_in = Some(listed);
    }
    Ok(())
}

/// `None` for a piece that shows no static mesh.
fn bake_piece(
    source: &Path,
    settings: &StandInSettings,
    renderer: &mut Option<Renderer>,
) -> Result<Option<StandIn>, String> {
    let mut scene = Scene::new();
    rusty_edit::load_from_file(&mut scene, &source.to_string_lossy()).map_err(|e| e.to_string())?;
    let progress = BakeProgress::default();
    let unread = painted_keeping(&scene, UnreadScene::for_probes(&scene), renderer);
    let read = unread.read(MAP_READS, &progress);
    let piece = read.expect("nothing cancels it");
    let Some(shape) = geometry(&piece, settings) else {
        return Ok(None);
    };
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let looks = atlas(&piece, &shape, settings, threads, &progress);
    let looks = looks.expect("nothing cancels it");
    StandIn::new(shape.vertices, shape.indices, looks).map(Some)
}

fn staging(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(STAGED);
    PathBuf::from(name)
}

fn publish(path: &Path) -> Result<(), String> {
    // lint: allow(atomic-write) moves a file `write_atomic` wrote whole
    std::fs::rename(staging(path), path).map_err(|e| format!("{}: {e}", path.display()))
}

/// A missing file is fine.
fn discard(path: &Path) {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            log::warn!("[Streaming] {}: not removed: {e}", path.display());
        }
        _ => {}
    }
}

/// Listed pieces that now show nothing, and an earlier cut's cells.
fn remove_stale(manifest: &Path, folder: &Path, world: &WorldManifest) {
    let listed: BTreeSet<PathBuf> = world
        .pieces
        .iter()
        .filter_map(|p| p.stand_in.as_ref())
        .map(|s| folder.join(s))
        .collect();
    for piece in world.pieces.iter().filter(|p| p.stand_in.is_none()) {
        discard(&folder.join(stand_in_path(&piece.scene)));
    }
    let name = manifest.file_name().and_then(|n| n.to_str());
    let Some(stem) = name.and_then(|n| n.strip_suffix(".world.json")) else {
        return;
    };
    let dir = match folder.as_os_str().is_empty() {
        true => Path::new("."),
        false => folder,
    };
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) => return log::warn!("[Streaming] {}: {e}", dir.display()),
    };
    for entry in entries.flatten() {
        let file = entry.file_name();
        let path = folder.join(&file);
        let cell = file.to_str().is_some_and(|f| is_cell_of(stem, f));
        if cell && !listed.contains(&path) {
            discard(&path);
        }
    }
}

fn is_cell_of(stem: &str, file: &str) -> bool {
    let cell = file
        .strip_suffix(SUFFIX)
        .and_then(|f| f.strip_suffix(".scene"))
        .and_then(|f| f.strip_prefix(stem))
        .and_then(|f| f.strip_prefix('_'));
    cell.is_some_and(|c| {
        c.split('_').count() == 3 && c.split('_').all(|i| i.parse::<i64>().is_ok())
    })
}

#[cfg(test)]
#[path = "stand_ins_tests.rs"]
mod tests;
