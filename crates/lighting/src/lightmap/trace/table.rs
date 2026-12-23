//! The tracer's light sources as plain rows, for the GPU tracer's next events to pick among in
//! the CPU's order.

use std::ops::Range;

use glam::Vec3;

use super::super::input::BakeScene;
use super::super::rays::triangles;
use super::grid::{GridFrame, GridItem};
use super::sources::Sources;

/// An emissive run's triangles, and where the emitter grid lists it.
#[derive(Clone, Debug, PartialEq)]
pub struct EmitterRow {
    pub radiance: Vec3,
    pub two_sided: bool,
    pub area: f32,
    pub lo: Vec3,
    pub hi: Vec3,
    /// Its triangles in [`SourceTable::emit_tris`].
    pub tris: Range<u32>,
    pub near: GridItem,
}

/// `upto`: the area of this triangle and every one of its emitter's before it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EmitTriRow {
    pub a: Vec3,
    pub e1: Vec3,
    pub e2: Vec3,
    pub normal: Vec3,
    pub upto: f32,
    /// Its place among its run's triangles.
    pub nth: u32,
}

/// No emitter, in [`SourceTable::run_emitters`].
pub const NO_EMITTER: u32 = u32::MAX;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SourceTable {
    /// Per light: listed everywhere (a directional light), ahead of the bounded ones.
    pub lamps_global: Vec<bool>,
    pub emitters: Vec<EmitterRow>,
    pub emit_tris: Vec<EmitTriRow>,
    /// Per mesh and run, its emitter, or [`NO_EMITTER`].
    pub run_emitters: Vec<Vec<u32>>,
    /// The emitter grid's cells.
    pub grid: GridFrame,
}

/// The sources a bake of `scene` picks among, as the CPU tracer builds them.
pub fn source_table(scene: &BakeScene) -> SourceTable {
    let sources = Sources::build(scene, &triangles(scene));
    let mut emit_tris = Vec::new();
    let emitters = (sources.emitters.iter().enumerate())
        .map(|(k, e)| {
            let first = emit_tris.len() as u32;
            emit_tris.extend(e.tris.iter().map(|t| EmitTriRow {
                a: t.a,
                e1: t.e1,
                e2: t.e2,
                normal: t.normal,
                upto: t.upto,
                nth: t.nth,
            }));
            EmitterRow {
                radiance: e.radiance,
                two_sided: e.two_sided,
                area: e.area,
                lo: e.lo,
                hi: e.hi,
                tris: first..emit_tris.len() as u32,
                near: sources.near.item(k, Some(e.reach())),
            }
        })
        .collect();
    let lamps = scene.lights.len();
    SourceTable {
        lamps_global: (0..lamps)
            .map(|i| sources.grid.item(i, None).global)
            .collect(),
        emitters,
        emit_tris,
        run_emitters: sources.by_run.clone(),
        grid: sources.near.frame(),
    }
}
