//! One map set per key, made once. A record beside the maps says what they were baked from, so
//! another scene or another day reuses them.

use std::path::Path;

use rusty_core::hash::fnv1a64;
use rusty_core::paths::to_slash;
use rusty_core::project::ContentRoots;
use rusty_scene::MaterialAsset;
use rusty_snyder::set_paths;

use super::recipe::Made;
use crate::authoring::material::maps::{bake_maps, fill_empty_maps, record_path};
use crate::authoring::material::{load_recipe, Loaded, MaterialLibrary};

/// The material to wear, and whether its maps are on disk already. The library's own is kept
/// where its recipe is this one: what was changed on it since stays.
pub(super) struct Ready {
    pub asset: MaterialAsset,
    pub baked: bool,
}

pub(super) fn check(
    made: &Made,
    materials: &MaterialLibrary,
    root: &Path,
    dir: &Path,
) -> Result<Ready, String> {
    let held = materials.get(&made.key);
    let held = held.filter(|m| m.maps_recipe == made.asset.maps_recipe);
    let mut asset = held.unwrap_or(&made.asset).clone();
    let Some(recipe) = &made.asset.maps_recipe else {
        return Ok(Ready { asset, baked: true });
    };
    let loaded = load_recipe(recipe, &ContentRoots::new(root))?;
    let prefix = format!("{}/{}", to_slash(dir).trim_end_matches('/'), made.maps);
    let paths = set_paths(&loaded.recipe, &prefix)?;
    let record = std::fs::read_to_string(record_path(dir, &made.maps)).ok();
    let baked = record.is_some_and(|r| r.trim() == print(&loaded, root))
        && paths.iter().all(|p| Path::new(p).is_file());
    if baked && held.is_none() {
        // `set_paths` runs in the recipe's own order of outputs.
        let slots = recipe.outputs.keys().cloned();
        fill_empty_maps(&mut asset, &slots.zip(paths).collect());
    }
    Ok(Ready { asset, baked })
}

pub(super) fn bake(ready: &mut Ready, maps: &str, root: &Path, dir: &Path) -> Result<(), String> {
    bake_maps(&mut ready.asset, maps, root, dir)?;
    let Some(recipe) = &ready.asset.maps_recipe else {
        return Ok(());
    };
    let loaded = load_recipe(recipe, &ContentRoots::new(root))?;
    let record = record_path(dir, maps);
    rusty_core::fs::written::write(&record, print(&loaded, root).as_bytes())
        .map_err(|e| format!("{}: {e}", record.display()))
}

/// The recipe with its graphs written out, and the files it reads.
fn print(loaded: &Loaded, root: &Path) -> String {
    let recipe = &loaded.recipe;
    let mut bytes = recipe.to_json().unwrap_or_default().into_bytes();
    let roots = ContentRoots::new(root);
    for (_, path) in recipe.image_paths().into_iter().chain(recipe.font_paths()) {
        let file = std::fs::read(roots.file(path)).unwrap_or_default();
        bytes.extend(fnv1a64(&file).to_le_bytes());
    }
    format!("{:016x}", fnv1a64(&bytes))
}
