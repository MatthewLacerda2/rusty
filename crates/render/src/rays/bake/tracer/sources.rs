//! A bake's light sources as `rt/bake_emit.wgsl` and `rt/bake_nee.wgsl` read them: its lamps,
//! `lightmap::SourceTable`'s emitters and grid, and its sky.

use glam::Vec3;

use super::lamps::Lamp;
use rusty_lighting::lightmap::{BakeScene, EmitterRow, SourceTable};
use rusty_scene::lighting::DiffuseModel;
use rusty_scene::AmbientRadiance;

/// `rt::bake_emit`'s `EMIT_*` flags and `SOURCES_*` flags.
const EMIT_GLOBAL: u32 = 1;
const EMIT_SPILLS: u32 = 2;
const EMIT_CELLS: u32 = 4;
const EMIT_TWO_SIDED: u32 = 8;
const HALF_LAMBERT: u32 = 1;
const SKY_SH: u32 = 2;

/// `rt::bake_emit`'s `BakeEmitter`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct Emitter {
    radiance: [f32; 3],
    area: f32,
    lo: [f32; 3],
    first: u32,
    hi: [f32; 3],
    count: u32,
    box_lo: [f32; 3],
    flags: u32,
    box_hi: [f32; 3],
    pub run: u32,
    cells_lo: [u32; 3],
    pad_b: u32,
    cells_hi: [u32; 3],
    pad_c: u32,
}

/// `rt::bake_emit`'s `BakeEmitTri`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct EmitTri {
    a: [f32; 3],
    upto: f32,
    e1: [f32; 3],
    nth: u32,
    e2: [f32; 3],
    pad_b: f32,
    normal: [f32; 3],
    pad_c: f32,
}

/// `rt::bake_emit`'s `BakeSources`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct Sources {
    lamps: u32,
    emitters: u32,
    flags: u32,
    pad: u32,
    grid_origin: [f32; 3],
    grid_cell: f32,
    grid_dims: [u32; 3],
    grid_filled: u32,
    sky: [[f32; 4]; 9],
}

/// What the GPU's next events pick among.
pub(super) struct Picked {
    pub lamps: Vec<Lamp>,
    pub emitters: Vec<Emitter>,
    pub tris: Vec<EmitTri>,
    pub sources: Sources,
}

fn emitter(row: &EmitterRow) -> Emitter {
    let near = row.near;
    let flags = (u32::from(near.global) * EMIT_GLOBAL)
        | (u32::from(near.spills) * EMIT_SPILLS)
        | (u32::from(near.cells.is_some()) * EMIT_CELLS)
        | (u32::from(row.two_sided) * EMIT_TWO_SIDED);
    let (cells_lo, cells_hi) = near.cells.unwrap_or_default();
    Emitter {
        radiance: row.radiance.to_array(),
        area: row.area,
        lo: row.lo.to_array(),
        first: row.tris.start,
        hi: row.hi.to_array(),
        count: row.tris.len() as u32,
        box_lo: near.lo.to_array(),
        flags,
        box_hi: near.hi.to_array(),
        cells_lo,
        cells_hi,
        ..Default::default()
    }
}

/// `AmbientRadiance::incoming` as nine SH coefficients or its polynomial's three terms.
fn sky(radiance: &AmbientRadiance) -> (bool, [[f32; 4]; 9]) {
    let mut out = [[0.0; 4]; 9];
    let row = |v: Vec3| v.extend(0.0).to_array();
    let (sky, equator, ground) = match *radiance {
        AmbientRadiance::Sky(sh) => {
            for (o, c) in out.iter_mut().zip(sh.coeffs) {
                *o = row(Vec3::from(c));
            }
            return (true, out);
        }
        AmbientRadiance::Hemisphere(sky) => (sky, sky * 0.625, sky * 0.25),
        AmbientRadiance::Trilight {
            sky,
            equator,
            ground,
        } => (sky, equator, ground),
    };
    out[0] = row(equator);
    out[1] = row((sky - ground) * 0.5);
    out[2] = row((sky + ground) * 0.5 - equator);
    (false, out)
}

pub(super) fn picked(scene: &BakeScene, table: &SourceTable) -> Picked {
    let global = |i: usize| table.lamps_global.get(i).copied().unwrap_or(false);
    let lamps: Vec<Lamp> = (scene.lights.iter().enumerate())
        .map(|(i, l)| Lamp::of(l, global(i)))
        .collect();
    let tris = (table.emit_tris.iter())
        .map(|t| EmitTri {
            a: t.a.to_array(),
            upto: t.upto,
            nth: t.nth,
            e1: t.e1.to_array(),
            e2: t.e2.to_array(),
            normal: t.normal.to_array(),
            ..Default::default()
        })
        .collect();
    let (sh, sky) = sky(&scene.sky);
    let half = u32::from(scene.diffuse == DiffuseModel::HalfLambert) * HALF_LAMBERT;
    let grid = table.grid;
    let sources = Sources {
        lamps: lamps.len() as u32,
        emitters: table.emitters.len() as u32,
        flags: half | (u32::from(sh) * SKY_SH),
        grid_origin: grid.origin.to_array(),
        grid_cell: grid.cell,
        grid_dims: grid.dims,
        grid_filled: u32::from(grid.filled),
        sky,
        ..Default::default()
    };
    let mut emitters: Vec<Emitter> = table.emitters.iter().map(emitter).collect();
    for (run, &k) in table.run_emitters.iter().flatten().enumerate() {
        if let Some(e) = emitters.get_mut(k as usize) {
            e.run = run as u32;
        }
    }
    Picked {
        lamps,
        emitters,
        tris,
        sources,
    }
}
