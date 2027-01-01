//! Where sound goes in a scene, as `Audio.BakePaths()` found it, and what it was found from.

mod inputs;
mod saved;

pub use inputs::{blocks_routes, collider_inputs, floor_hash, hand_zones, occluders, HandZone};
pub use saved::{apply, load, path_of, read, save, save_of, SoundPathsFile};

use std::sync::Arc;

use rusty_acoustics::{compare, Difference, SoundPaths};

use crate::Scene;

pub type SceneSoundPaths = Option<Arc<SoundPaths>>;

/// How many changed objects a line names.
const NAMED: usize = 3;

impl Scene {
    /// What changed in the active scene since its sound paths were baked; `None` when nothing
    /// did, or when it has none.
    pub fn sound_paths_out_of_date(&self) -> Option<String> {
        let from = &self.sound_paths.as_ref()?.from;
        let (ids, colliders) = collider_inputs(self);
        let zones = hand_zones(self);
        let (zone_ids, zones): (Vec<u32>, Vec<_>) = zones.iter().map(|z| (z.id, z.input)).unzip();
        let mut parts = Vec::new();
        let colliders = compare(&from.colliders, &colliders);
        self.tell(&mut parts, "static collider", &colliders, &ids);
        let zones = compare(&from.hand_zones, &zones);
        self.tell(&mut parts, "sound zone", &zones, &zone_ids);
        if from.floor != 0 && from.floor != floor_hash(&self.nav_settings) {
            parts.push("navmesh settings changed".into());
        }
        (!parts.is_empty()).then(|| parts.join(", "))
    }

    fn tell(&self, parts: &mut Vec<String>, what: &str, changes: &Difference, ids: &[u32]) {
        let s = |n: usize| if n == 1 { "" } else { "s" };
        for (how, of) in [
            ("moved", &changes.moved),
            ("changed sound_absorption", &changes.resurfaced),
            ("added", &changes.added),
        ] {
            if of.is_empty() {
                continue;
            }
            let mut names: Vec<String> = (of.iter().take(NAMED))
                .map(|&k| match self.world.name(ids[k]) {
                    Some(n) if !n.is_empty() => n.to_string(),
                    _ => format!("#{}", ids[k]),
                })
                .collect();
            if of.len() > NAMED {
                names.push("…".into());
            }
            let n = of.len();
            parts.push(format!("{n} {what}{} {how}: {}", s(n), names.join(", ")));
        }
        if changes.removed > 0 {
            let n = changes.removed;
            parts.push(format!("{n} {what}{} removed", s(n)));
        }
    }

    /// Stale paths still serve: one line says what changed.
    pub fn say_stale_sound_paths(&self, path: Option<&str>) {
        let Some(changes) = self.sound_paths_out_of_date() else {
            return;
        };
        let name = path.and_then(|p| std::path::Path::new(p).file_name());
        let name = name.map_or("the scene".into(), |n| n.to_string_lossy());
        log::warn!(
            "[Audio] {name}: the sound paths are out of date ({changes}); run Audio.BakePaths()"
        );
    }

    /// By handle, in load order; 0 is the World's one scene.
    pub fn sound_paths_sets(&self) -> Vec<(u32, &SceneSoundPaths)> {
        self.in_load_order(&self.sound_paths, |p| &p.sound)
    }
}

#[cfg(test)]
mod tests;
