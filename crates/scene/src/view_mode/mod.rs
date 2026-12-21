//! Debug view modes (Unity's *Draw Mode*): what a camera draws instead of its lit colour,
//! dev builds only (`docs/api/Camera.md`, *Debug view modes*). A mode is a row of
//! [`VIEW_MODES`] (`rusty_core::view_mode`) and its `forward/view_modes/<name>.wgsl`;
//! `crates/render/src/CLAUDE.md`, *Adding a debug view mode*.

use std::collections::BTreeMap;

use rusty_core::view_mode::rows;
pub use rusty_core::view_mode::{Row, VIEW_MODES};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ViewMode(u32);

impl ViewMode {
    pub const SHADED: ViewMode = ViewMode(0);
    /// `LodLevel`: each mesh tinted by the LOD level its camera drew.
    pub const LOD_LEVEL: ViewMode = ViewMode(14);
    /// `LightmapDensity`: each static mesh's lightmap texels as the next bake would size them.
    pub const LIGHTMAP_DENSITY: ViewMode = ViewMode(15);

    pub const WIREFRAME: ViewMode = ViewMode(16);
    pub const SHADED_WIREFRAME: ViewMode = ViewMode(17);

    pub fn parse(name: &str) -> Result<ViewMode, String> {
        rows()
            .iter()
            .find(|row| row.name == name)
            .map(|row| ViewMode(row.id))
            .ok_or_else(|| format!("unknown view mode `{name}`: one of {}", names().join(", ")))
    }

    pub fn id(self) -> u32 {
        self.0
    }

    pub fn name(self) -> &'static str {
        rows()
            .iter()
            .find(|row| row.id == self.0)
            .map_or("Shaded", |row| row.name)
    }

    /// The id the forward shader gets: `ShadedWireframe` is `"Shaded"` under its lines.
    pub fn shader_id(self) -> u32 {
        match self {
            Self::SHADED_WIREFRAME => Self::SHADED.0,
            _ => self.0,
        }
    }

    /// Whether `render::passes::wireframe` draws lines over the image.
    pub fn lines(self) -> bool {
        self == Self::WIREFRAME || self == Self::SHADED_WIREFRAME
    }

    pub fn shaded(self) -> bool {
        self == Self::SHADED
    }
}

/// Sorted.
pub fn names() -> Vec<&'static str> {
    let mut names: Vec<_> = rows().iter().map(|row| row.name).collect();
    names.sort_unstable();
    names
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

    /// Whether any camera, the free view camera included, draws `mode`.
    pub fn any(&self, mode: ViewMode) -> bool {
        self.0.values().any(|&m| m == mode)
    }

    pub fn retain(&mut self, mut keep: impl FnMut(u32) -> bool) {
        self.0.retain(|id, _| id.is_none_or(&mut keep));
    }
}

impl crate::Scene {
    /// Whether any camera, the free camera included, draws `mode` (dev builds only).
    pub fn any_view_mode(&self, mode: ViewMode) -> bool {
        #[cfg(feature = "dev")]
        return self.cameras.view_modes.any(mode);
        // lint: allow(gpu-default-only) ship stub: no camera draws a view mode
        #[cfg(not(feature = "dev"))]
        {
            let _ = mode;
            false
        }
    }

    pub fn view_mode(&self, camera: Option<u32>) -> ViewMode {
        #[cfg(feature = "dev")]
        return self.cameras.view_modes.of(camera);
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
