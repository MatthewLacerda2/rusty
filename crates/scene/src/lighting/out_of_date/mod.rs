//! stored-format: `inputs` in the scene file's `lightmaps` block
//!
//! What a lightmap bake read, so an edit since says its lightmaps are out of date (Unity's
//! Lighting window); the stale maps still draw.

mod compare;
mod parts;
mod prints;
mod watch;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::settings::BakeSettings;
use super::{DiffuseModel, MixedLightingMode};
use crate::runtime::renumber::Moves;

pub use compare::{Change, ChangeKind, OutOfDate};
pub use prints::kept_inputs;
pub use watch::Watch;

#[cfg(test)]
mod compare_tests;
#[cfg(test)]
mod sides_tests;
#[cfg(test)]
mod sky_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod vertex_color_tests;
#[cfg(test)]
mod watch_tests;

/// Where an entity is, and what it is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Print {
    pub pose: u64,
    pub shape: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SceneInputs {
    pub settings: BakeSettings,
    #[serde(default)]
    pub diffuse_model: DiffuseModel,
    #[serde(default)]
    pub mixed_lighting_mode: MixedLightingMode,
    pub environment: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BakedInputs {
    /// `None`: nothing recorded, so never out of date.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scene: Option<SceneInputs>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty", with = "rows")]
    pub meshes: BTreeMap<u32, Print>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty", with = "rows")]
    pub lights: BTreeMap<u32, Print>,
}

impl BakedInputs {
    pub fn is_empty(&self) -> bool {
        self.scene.is_none() && self.meshes.is_empty() && self.lights.is_empty()
    }

    pub fn retain(&mut self, keep: impl Fn(u32) -> bool) {
        self.meshes.retain(|&id, _| keep(id));
        self.lights.retain(|&id, _| keep(id));
    }

    /// A deleted entity's row keeps its id, so it gives way to a live one moved onto it.
    pub fn remap(&self, moves: &Moves) -> Self {
        let map = |prints: &BTreeMap<u32, Print>| {
            let mut out = BTreeMap::new();
            let (moved, kept): (Vec<_>, Vec<_>) = prints
                .iter()
                .partition(|(&id, _)| moves.moved(id).is_some());
            out.extend(kept.into_iter().map(|(&id, &p)| (id, p)));
            out.extend(moved.into_iter().map(|(&id, &p)| (moves.to(id), p)));
            out
        };
        Self {
            scene: self.scene,
            meshes: map(&self.meshes),
            lights: map(&self.lights),
        }
    }

    /// Rows only: each scene's settings stay with its part (`LightmapPart::inputs`), and
    /// `incoming`'s ids are already past the World's.
    pub fn join(&mut self, incoming: BakedInputs) {
        self.meshes.extend(incoming.meshes);
        self.lights.extend(incoming.lights);
    }
}

/// `[[entity, pose, shape], …]`.
mod rows {
    use super::{BTreeMap, Print};
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(
        prints: &BTreeMap<u32, Print>,
        out: S,
    ) -> Result<S::Ok, S::Error> {
        out.collect_seq(prints.iter().map(|(&id, p)| (id, p.pose, p.shape)))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        input: D,
    ) -> Result<BTreeMap<u32, Print>, D::Error> {
        let rows = Vec::<(u32, u64, u64)>::deserialize(input)?;
        Ok(rows
            .into_iter()
            .map(|(id, pose, shape)| (id, Print { pose, shape }))
            .collect())
    }
}
