//! The debug view modes' table (`docs/api/Camera.md`, *Debug view modes*), here because
//! `rusty_scene` parses names against it and `rusty_shadergen` generates the shader's dispatch
//! from it, and neither sits above the other.

use std::cell::RefCell;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    pub name: &'static str,
    pub id: u32,
    /// Shades a white, non-metal surface (normal and roughness kept): a lighting mode.
    pub white: bool,
}

const fn row(name: &'static str, id: u32) -> Row {
    Row {
        name,
        id,
        white: false,
    }
}

const fn on_white(name: &'static str, id: u32) -> Row {
    Row {
        name,
        id,
        white: true,
    }
}

/// Sorted by name; `"Shaded"` is id 0.
pub const VIEW_MODES: &[Row] = &[
    row("Albedo", 1),
    row("AmbientOcclusion", 6),
    on_white("DirectOnly", 8),
    row("Emissive", 5),
    on_white("IndirectOnly", 9),
    row("IndirectSource", 10),
    row("LightCount", 11),
    on_white("LightingOnly", 7),
    row("LightmapDensity", 15),
    row("LodLevel", 14),
    row("Metallic", 3),
    row("MipLevel", 13),
    row("Normals", 2),
    row("Overdraw", 18),
    row("Roughness", 4),
    row("Shaded", 0),
    row("ShadedWireframe", 17),
    row("ShadowCascades", 12),
    row("SurfaceCache", 19),
    row("Wireframe", 16),
];

/// `IndirectOnly` → `indirect_only`: its WGSL file and module.
pub fn snake(name: &str) -> String {
    let mut out = String::new();
    for (i, c) in name.chars().enumerate() {
        if c.is_uppercase() && i > 0 {
            out.push('_');
        }
        out.push(c.to_ascii_lowercase());
    }
    out
}

thread_local! {
    static ADDED: RefCell<Vec<(Row, &'static str)>> = const { RefCell::new(Vec::new()) };
}

/// [`VIEW_MODES`] and, on this thread, the rows [`add`] gave.
pub fn rows() -> Vec<Row> {
    let mut rows = VIEW_MODES.to_vec();
    ADDED.with_borrow(|added| rows.extend(added.iter().map(|(row, _)| *row)));
    rows
}

/// The WGSL [`add`] gave mode `name` on this thread.
pub fn added_source(name: &str) -> Option<&'static str> {
    ADDED.with_borrow(|added| {
        added
            .iter()
            .find(|(row, _)| row.name == name)
            .map(|(_, wgsl)| *wgsl)
    })
}

/// A test hook (other crates' tests call it): on this thread, mode `row` with `wgsl` as its
/// file, as if both were checked in.
#[doc(hidden)]
pub fn add(row: Row, wgsl: &'static str) {
    ADDED.with_borrow_mut(|added| added.push((row, wgsl)));
}
