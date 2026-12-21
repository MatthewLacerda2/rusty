//! A bake of several loaded scenes, as Unity's: it traces every loaded scene's geometry and
//! lights, and writes each scene's pages beside its own file.

use std::collections::BTreeMap;

use rusty_lighting::lightmap::{BakeProgress, Lightmap};
use rusty_scene::lighting::lightmap_set::LightmapSet;
use rusty_scene::lighting::out_of_date::{kept_inputs, BakedInputs, SceneInputs};
use rusty_scene::runtime::membership::Member;
use rusty_scene::Scene;

use super::write::{clear_old, write_pages};
use super::{encode_pages, EncodedPages};
use rusty_edit::LightingSave;

pub const UNSAVED_LOADED: &str =
    "save every loaded scene before baking lightmaps: an unsaved one has no folder for its pages";

/// The scenes a bake writes, in load order, and which one each entity's map goes to.
#[derive(Clone, Debug)]
pub struct Targets {
    pub scenes: Vec<(u32, String)>,
    owner: BTreeMap<u32, usize>,
    /// Each non-active scene's own settings and environment, which its file is checked against.
    kept: BTreeMap<u32, SceneInputs>,
}

impl Targets {
    pub fn one(path: &str) -> Self {
        Self {
            scenes: vec![(0, path.to_string())],
            owner: BTreeMap::new(),
            kept: BTreeMap::new(),
        }
    }

    /// `path` is the active scene's.
    pub fn of(scene: &Scene, path: &str) -> Result<Self, String> {
        let Some(active) = scene.active_handle() else {
            return Ok(Self::one(path));
        };
        let mut scenes = Vec::new();
        let mut kept = BTreeMap::new();
        for handle in scene.loaded.handles() {
            if handle != active {
                kept.extend(kept_inputs(scene, handle).map(|i| (handle, i)));
            }
            let file = match handle == active {
                true => Some(path.to_string()),
                false => scene.loaded.path_of(handle).map(str::to_string),
            };
            scenes.push((handle, file.ok_or(UNSAVED_LOADED)?));
        }
        let index = |h: u32| scenes.iter().position(|(s, _)| *s == h);
        let mut owner = BTreeMap::new();
        for &id in scene.world.ids() {
            if let Some(Member::Scene(Some(h))) = scene.member_of(id) {
                owner.extend(index(h).map(|i| (id, i)));
            }
        }
        Ok(Self {
            scenes,
            owner,
            kept,
        })
    }

    /// Each scene's maps; one not in a loaded scene (`DontDestroyOnLoad`) goes to the first.
    pub fn split(&self, maps: Vec<Lightmap>) -> Vec<Vec<Lightmap>> {
        let mut out: Vec<Vec<Lightmap>> = self.scenes.iter().map(|_| Vec::new()).collect();
        for map in maps {
            let at = self.owner.get(&map.entity).copied().unwrap_or(0);
            out[at].push(map);
        }
        out
    }
}

/// `None` once cancelled.
pub fn encode_split(
    maps: Vec<Lightmap>,
    targets: &Targets,
    max_page: u32,
    progress: &BakeProgress,
) -> Result<Option<Vec<EncodedPages>>, String> {
    let mut pages = Vec::with_capacity(targets.scenes.len());
    for (maps, (_, path)) in targets.split(maps).into_iter().zip(&targets.scenes) {
        match encode_pages(maps, max_page, progress, path)? {
            Some(encoded) => pages.push(encoded),
            None => return Ok(None),
        }
    }
    Ok(Some(pages))
}

/// In edit mode a folder's old pages go only once its file names the new ones.
pub fn apply_scenes(
    scene: &mut Scene,
    targets: &Targets,
    encoded: &[EncodedPages],
    inputs: &BakedInputs,
) -> Result<usize, String> {
    let mut parts = Vec::with_capacity(encoded.len());
    for ((handle, path), pages) in targets.scenes.iter().zip(encoded) {
        let mut set = write_pages(scene, path, pages)?;
        set.inputs = inputs.clone();
        if let Some(kept) = targets.kept.get(handle) {
            set.inputs.scene = Some(*kept);
        }
        parts.push((*handle, set));
    }
    let owned: Vec<(u32, String, LightmapSet)> = (targets.scenes.iter().zip(&parts))
        .map(|((handle, path), (_, set))| (*handle, path.clone(), set.clone()))
        .collect();
    scene.lightmaps = LightmapSet::joined(parts).into();
    let files = scene.active_handle().is_some() && !scene.is_playing();
    for (handle, path, set) in owned {
        if !files || file_takes(scene, handle, &path) {
            clear_old(&path, &set);
        }
    }
    Ok(encoded.iter().map(|e| e.maps).sum())
}

fn file_takes(scene: &Scene, handle: u32, path: &str) -> bool {
    let why = match rusty_edit::scenes::save_scene_lightmaps(scene, handle) {
        Ok(LightingSave::Written) => return true,
        Ok(LightingSave::NeedsSceneSave) => "it cannot be rewritten field by field".to_string(),
        Err(e) => e,
    };
    log::warn!(
        "[LightmapBake] {path}: its lightmaps are not written into the file ({why}), so its old \
         pages are kept: save the scene to keep the new ones"
    );
    false
}

#[cfg(test)]
mod backup_tests;
#[cfg(test)]
mod file_tests;
#[cfg(test)]
mod job_tests;
#[cfg(test)]
mod lifecycle_tests;
#[cfg(test)]
mod record_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod uv_print_tests;
