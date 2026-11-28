//! A bake of several loaded scenes, as Unity's: it traces every loaded scene's geometry and
//! lights, and writes each scene's pages beside its own file.

use std::collections::BTreeMap;

use rusty_lighting::lightmap::{BakeProgress, Lightmap};
use rusty_scene::lighting::lightmap_set::LightmapSet;
use rusty_scene::runtime::membership::Member;
use rusty_scene::Scene;

use super::write::write_scene;
use super::{encode_pages, EncodedPages};

pub const UNSAVED_LOADED: &str =
    "save every loaded scene before baking lightmaps: an unsaved one has no folder for its pages";

/// The scenes a bake writes, in load order, and which one each entity's map goes to.
#[derive(Clone, Debug)]
pub struct Targets {
    pub scenes: Vec<(u32, String)>,
    owner: BTreeMap<u32, usize>,
}

impl Targets {
    pub fn one(path: &str) -> Self {
        Self {
            scenes: vec![(0, path.to_string())],
            owner: BTreeMap::new(),
        }
    }

    /// `path` is the active scene's.
    pub fn of(scene: &Scene, path: &str) -> Result<Self, String> {
        let Some(active) = scene.active_handle() else {
            return Ok(Self::one(path));
        };
        let mut scenes = Vec::new();
        for handle in scene.loaded.handles() {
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
        Ok(Self { scenes, owner })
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

/// Each target's maps encoded, spilled beside its own file; `None` once cancelled.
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

/// Writes each scene's pages into its own folder; the World's set joins them.
pub fn apply_scenes(
    scene: &mut Scene,
    targets: &Targets,
    encoded: &[EncodedPages],
) -> Result<usize, String> {
    let mut parts = Vec::with_capacity(encoded.len());
    for ((handle, path), pages) in targets.scenes.iter().zip(encoded) {
        parts.push((*handle, write_scene(scene, path, pages)?));
    }
    scene.lightmaps = LightmapSet::joined(parts).into();
    Ok(encoded.iter().map(|e| e.maps).sum())
}

#[cfg(test)]
#[path = "scenes_job_tests.rs"]
mod job_tests;
#[cfg(test)]
#[path = "scenes_tests.rs"]
mod tests;
