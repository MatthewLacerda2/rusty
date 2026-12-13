//! Debug view modes (Unity's *Draw Mode*): what a camera draws instead of its lit colour,
//! dev builds only (`docs/api/Camera.md`, *Debug view modes*). A mode is a row of
//! [`VIEW_MODES`] and a `VIEW_<NAME>` case of `forward/view_mode.wgsl`, held equal by tests.

use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug)]
pub struct Row {
    pub name: &'static str,
    pub id: u32,
}

const fn row(name: &'static str, id: u32) -> Row {
    Row { name, id }
}

/// Sorted by name; `id` is what the shader switches on.
pub const VIEW_MODES: &[Row] = &[
    row("Albedo", 1),
    row("AmbientOcclusion", 6),
    row("DirectOnly", 8),
    row("Emissive", 5),
    row("IndirectOnly", 9),
    row("IndirectSource", 10),
    row("LightingOnly", 7),
    row("Metallic", 3),
    row("Normals", 2),
    row("Roughness", 4),
    row("Shaded", 0),
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ViewMode(u32);

impl ViewMode {
    pub const SHADED: ViewMode = ViewMode(0);

    pub fn parse(name: &str) -> Result<ViewMode, String> {
        VIEW_MODES
            .iter()
            .find(|row| row.name == name)
            .map(|row| ViewMode(row.id))
            .ok_or_else(|| format!("unknown view mode `{name}`: one of {}", names().join(", ")))
    }

    pub fn id(self) -> u32 {
        self.0
    }

    pub fn name(self) -> &'static str {
        VIEW_MODES
            .iter()
            .find(|row| row.id == self.0)
            .map_or("Shaded", |row| row.name)
    }

    pub fn shaded(self) -> bool {
        self == Self::SHADED
    }
}

pub fn names() -> Vec<&'static str> {
    VIEW_MODES.iter().map(|row| row.name).collect()
}

/// By camera entity, `None` the free view camera; one not listed draws `"Shaded"`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ViewModes(BTreeMap<Option<u32>, ViewMode>);

impl ViewModes {
    pub fn set(&mut self, camera: Option<u32>, mode: ViewMode) {
        if mode.shaded() {
            self.0.remove(&camera);
        } else {
            self.0.insert(camera, mode);
        }
    }

    pub fn of(&self, camera: Option<u32>) -> ViewMode {
        self.0.get(&camera).copied().unwrap_or_default()
    }

    pub fn retain(&mut self, mut keep: impl FnMut(u32) -> bool) {
        self.0.retain(|id, _| id.is_none_or(&mut keep));
    }
}

impl crate::Scene {
    /// What each camera entity keeps by id (its history cuts, its view mode), kept for `keep`'s.
    pub fn retain_camera_state(&mut self, mut keep: impl FnMut(u32) -> bool) {
        self.history_cuts.retain(&mut keep);
        #[cfg(feature = "dev")]
        self.view_modes.retain(keep);
    }

    pub fn view_mode(&self, camera: Option<u32>) -> ViewMode {
        #[cfg(feature = "dev")]
        return self.view_modes.of(camera);
        // lint: allow(gpu-default-only) ship stub: "Shaded", what the dev GPU tests draw with no mode set
        #[cfg(not(feature = "dev"))]
        {
            let _ = camera;
            ViewMode::SHADED
        }
    }
}

#[cfg(test)]
mod tests;
