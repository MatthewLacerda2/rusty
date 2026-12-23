#define_import_path rt::bake_emit

// A lightmap bake's light sources on the GPU besides its lamps: emissive surfaces
// (`trace::emitter`), the emitter grid's lists (`trace::grid::LightGrid::near`) and the sky
// (`AmbientRadiance::incoming`), mirrored from `lighting::lightmap::SourceTable` by
// `rays::bake::tracer::sources`.

#import rt::bake::bake_runs
#import rt::bake_cut::{cut_open, CUT_NONE}
#import rt::bake_paint::{paint_emission, PAINT_NONE}
#import rt::bake_light::{bake_luminance, LAMP_EMIT_OFFSET}
#import lighting::falloff::FALLOFF_EPSILON_SQ
#import lighting::sh::sh_basis

// `BakeEmitter::flags`: listed everywhere; listed past the grid's cells inside its box;
// listed in the cells `cells_lo..=cells_hi`; its back emits too.
const EMIT_GLOBAL: u32 = 1u;
const EMIT_SPILLS: u32 = 2u;
const EMIT_CELLS: u32 = 4u;
const EMIT_TWO_SIDED: u32 = 8u;
// `BakeSources::flags`.
const SOURCES_HALF_LAMBERT: u32 = 1u;
const SOURCES_SKY_SH: u32 = 2u;

// `lo`/`hi` bound its triangles; `box_lo`/`box_hi` its reach, as the grid holds it;
// `run`: its place in `rt::bake::bake_runs`.
struct BakeEmitter {
    radiance: vec3<f32>,
    area: f32,
    lo: vec3<f32>,
    first: u32,
    hi: vec3<f32>,
    count: u32,
    box_lo: vec3<f32>,
    flags: u32,
    box_hi: vec3<f32>,
    run: u32,
    cells_lo: vec3<u32>,
    pad_b: u32,
    cells_hi: vec3<u32>,
    pad_c: u32,
};

// `nth`: its place among its run's triangles.
struct BakeEmitTri {
    a: vec3<f32>,
    upto: f32,
    edge_a: vec3<f32>,
    nth: u32,
    edge_b: vec3<f32>,
    pad_b: f32,
    normal: vec3<f32>,
    pad_c: f32,
};

// The sky is SH9 radiance (`sky[0..9]`) under `SOURCES_SKY_SH`, else `incoming`'s
// polynomial in y: `sky[0..3]` its equator, odd and kink terms.
struct BakeSources {
    lamp_count: u32,
    emitter_count: u32,
    flags: u32,
    pad: u32,
    grid_origin: vec3<f32>,
    grid_cell: f32,
    grid_dims: vec3<u32>,
    grid_filled: u32,
    sky: array<vec4<f32>, 9>,
};

@group(0) @binding(3) var<storage, read> emitters: array<BakeEmitter>;
@group(0) @binding(4) var<storage, read> emit_tris: array<BakeEmitTri>;
@group(0) @binding(5) var<uniform> sources: BakeSources;

fn sources_half_lambert() -> bool {
    return (sources.flags & SOURCES_HALF_LAMBERT) != 0u;
}

// `Tracer::sky`: what a path escaping along unit `dir` gathers, never below zero.
fn bake_sky(dir: vec3<f32>) -> vec3<f32> {
    var out = vec3<f32>(0.0);
    if (sources.flags & SOURCES_SKY_SH) != 0u {
        let len = length(dir);
        let d = select(vec3<f32>(0.0), dir / len, len > 0.0);
        let basis = sh_basis(d);
        for (var i = 0u; i < 9u; i++) {
            out += sources.sky[i].xyz * basis[i];
        }
    } else {
        let equator = sources.sky[0].xyz;
        let odd = sources.sky[1].xyz;
        let kink = sources.sky[2].xyz;
        let y = dir.y;
        let p2 = 1.5 * y * y - 0.5;
        out = equator + kink * 0.5 + odd * (1.5 * y) + kink * (2.5 * p2);
    }
    return max(out, vec3<f32>(0.0));
}

// `LightGrid::near` for emitter `k` at `p`, past its global entries: its cell's list inside
// the cells, the spill list outside them.
fn emitter_near(k: u32, p: vec3<f32>) -> bool {
    let e = emitters[k];
    let lo = sources.grid_origin;
    let hi = lo + vec3<f32>(sources.grid_dims) * sources.grid_cell;
    let inside = sources.grid_filled != 0u && all(p >= lo) && all(p <= hi);
    if !inside {
        return (e.flags & EMIT_SPILLS) != 0u && all(p >= e.box_lo) && all(p <= e.box_hi);
    }
    if (e.flags & EMIT_CELLS) == 0u {
        return false;
    }
    let f = (p - lo) / sources.grid_cell;
    let top = vec3<f32>(sources.grid_dims - vec3<u32>(1u));
    let c = vec3<u32>(min(max(f, vec3<f32>(0.0)), top));
    return all(c >= e.cells_lo) && all(c <= e.cells_hi);
}

// `Emitter::weight`: a bound steering the pick, 0 where the point faces away from its box.
fn emitter_weight(k: u32, point: vec3<f32>, normal: vec3<f32>) -> f32 {
    let e = emitters[k];
    var facing = false;
    for (var c = 0u; c < 8u; c++) {
        let corner = select(e.lo, e.hi, vec3<bool>((c & 1u) != 0u, (c & 2u) != 0u, (c & 4u) != 0u));
        facing = facing || dot(corner - point, normal) > 0.0;
    }
    if !facing {
        return 0.0;
    }
    let near = clamp(point, e.lo, e.hi) - point;
    let d2 = dot(near, near);
    return bake_luminance(e.radiance) * e.area / max(d2, e.area / 3.14159265358979);
}

// `Emitter::pdf`: the area pick's density over solid angle.
fn emitter_pdf(k: u32, d: f32, cos_emit: f32) -> f32 {
    return select(0.0, d * d / (cos_emit * emitters[k].area), cos_emit > 0.0);
}

// `Emitter::radiance`.
fn emitter_radiance(k: u32, nth: u32, bary: vec2<f32>) -> vec3<f32> {
    let paint = bake_runs[emitters[k].run].paint;
    if paint != PAINT_NONE {
        return paint_emission(paint, nth, bary);
    }
    return emitters[k].radiance;
}

// `ok` false where nothing arrives; `lit` already scaled by both cosines and the distance.
struct Emitted {
    ok: bool,
    to: vec3<f32>,
    d: f32,
    lit: vec3<f32>,
    pdf: f32,
};

// `Emitter::arrival`: a point on emitter `k` by area, from three draws.
fn emitter_arrival(k: u32, point: vec3<f32>, normal: vec3<f32>, u: vec3<f32>) -> Emitted {
    let e = emitters[k];
    let none = Emitted(false, vec3<f32>(0.0), 0.0, vec3<f32>(0.0), 0.0);
    let at = u.x * e.area;
    // `partition_point(|t| t.upto <= at)`, kept to the last.
    var lo = 0u;
    var hi = e.count;
    while lo < hi {
        let mid = (lo + hi) / 2u;
        if emit_tris[e.first + mid].upto <= at {
            lo = mid + 1u;
        } else {
            hi = mid;
        }
    }
    let t = emit_tris[e.first + min(lo, e.count - 1u)];
    var s = u.y;
    var r = u.z;
    if s + r > 1.0 {
        s = 1.0 - s;
        r = 1.0 - r;
    }
    let run = bake_runs[e.run];
    if run.cut != CUT_NONE && cut_open(run.cut, t.nth, run.cutoff, vec2<f32>(s, r)) {
        return none;
    }
    let behind = (e.flags & EMIT_TWO_SIDED) != 0u && dot(point - t.a, t.normal) < 0.0;
    let facing = select(t.normal, -t.normal, behind);
    let aim = t.a + t.edge_a * s + t.edge_b * r + facing * LAMP_EMIT_OFFSET;
    let offset = aim - point;
    let d = length(offset);
    if !(d > 0.0 && d <= 3.40282347e38) {
        return none;
    }
    let dir = offset / d;
    let cos_emit = -dot(dir, facing);
    let cos_recv = dot(dir, normal);
    if cos_emit <= 0.0 || cos_recv <= 0.0 {
        return none;
    }
    let scale = cos_emit * cos_recv * e.area / max(d * d, FALLOFF_EPSILON_SQ);
    return Emitted(true, dir, d, emitter_radiance(k, t.nth, vec2<f32>(s, r)) * scale, emitter_pdf(k, d, cos_emit));
}
