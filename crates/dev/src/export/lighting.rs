//! The export's lighting check: every scene it ships whose static meshes take lightmaps has a
//! recorded bake, and the scene still matches it. A game never ships stale light unasked;
//! Unity only warns here, but an agent exports unattended.

use std::path::Path;

use crate::bake::queue::select::{resolve, Selection};
use rusty_core::project::ASSETS_DIR;
use rusty_scene::lighting::lightmap_set::bakes_mesh;
use rusty_scene::Scene;

/// The flag that ships a stale or missing bake anyway.
pub const ALLOW_STALE: &str = "--allow-stale-lighting";

/// One line per shipped scene whose lighting is missing, out of date, or unreadable.
pub fn stale_scenes(root: &Path) -> Vec<String> {
    let all = resolve(root, &Selection::All { except: Vec::new() });
    let shipped = all
        .into_iter()
        .filter(|p| p.starts_with(&format!("{ASSETS_DIR}/")));
    shipped.filter_map(|path| check(root, &path)).collect()
}

fn check(root: &Path, path: &str) -> Option<String> {
    let file = crate::bake::queue::scene::at(root, path);
    let mut scene = Scene::new();
    match rusty_edit::load_from_file(&mut scene, &file) {
        Err(e) if !e.replaced_world() => return Some(format!("{path}: cannot be checked ({e})")),
        _ => {}
    }
    let takes_lightmaps = scene.world.ids().iter().any(|&id| bakes_mesh(&scene, id));
    if !takes_lightmaps {
        return None;
    }
    if !scene.lightmaps.has_record() {
        return Some(format!(
            "{path}: no recorded lightmap bake (never baked, or baked before bakes recorded \
             their inputs); run Lighting.Generate()"
        ));
    }
    scene.lighting_out_of_date().line(path)
}

/// `Err` naming every stale scene, unless `allow`, which only warns.
pub fn hold(root: &Path, allow: bool) -> Result<(), String> {
    let stale = stale_scenes(root);
    if stale.is_empty() {
        return Ok(());
    }
    let list = stale.join("\n  ");
    if allow {
        eprintln!("[Export] shipping stale lighting ({ALLOW_STALE}):\n  {list}");
        return Ok(());
    }
    Err(format!(
        "scenes whose lighting is missing or out of date:\n  {list}\nbake them \
         (`export --bake all`, or Generate Lighting in the editor), or pass {ALLOW_STALE} to \
         ship them as they are"
    ))
}

#[cfg(test)]
#[path = "lighting_tests.rs"]
mod tests;
