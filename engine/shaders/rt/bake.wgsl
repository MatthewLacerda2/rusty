#define_import_path rt::bake

// A lightmap bake's ray tree (`render::rays::bake`): one level over world-space triangles.
// The structs mirror `bake::{BakeTri, BakeRunData, Corner, Header}` and `rays::build::Node` byte
// for byte. As the CPU bake's `lighting::lightmap::rays`: both faces hit, a ray starts `t_min`
// along itself, and a triangle stops it only when its flags hold one of the bits it needs.

#import rt::bake_cut::cut_open
#import rt::bake_paint::{paint_albedo, PAINT_NONE}

const BAKE_NONE: u32 = 0xffffffffu;
// No light's place, nor a triangle's `lamp`.
const BAKE_LAMPLESS: u32 = 0xfffffffeu;
const BAKE_SEEN: u32 = 0x40000000u;
const BAKE_BLOCKS: u32 = 0x80000000u;
const BAKE_GLOWS: u32 = 0x20000000u;
const BAKE_CUT: u32 = 0x10000000u;
// Panes: bounce, shadow.
const BAKE_FILTERS: u32 = 0x08000000u;
const BAKE_DIMS: u32 = 0x04000000u;
const BAKE_RUN: u32 = 0x03ffffffu;
// `BakeRun::flags`.
const RUN_TWO_SIDED: u32 = 1u;
const RUN_MULTIPLIES: u32 = 2u;
// `build::MAX_DEPTH` + 1.
const BAKE_STACK: u32 = 49u;
// `trace::SURFACE_OFFSET`, world units: a ray leaves a surface this far along its normal.
const BAKE_SURFACE_OFFSET: f32 = 1e-3;
const BAKE_PI: f32 = 3.14159265358979;

struct BakeHeader {
    root: u32,
    tris: u32,
    glowing: u32,
    panes: u32,
};

struct BakeNode {
    lo: vec3<f32>,
    first: u32,
    hi: vec3<f32>,
    count: u32,
};

// `lamp`: the light it never shades (`lightmap::BakeMesh::lamp`), or `BAKE_NONE`.
struct BakeTri {
    a: vec3<f32>,
    word: u32,
    b: vec3<f32>,
    tri: u32,
    c: vec3<f32>,
    lamp: u32,
};

// `emitter`: in `lightmap::SourceTable::emitters`; `cut`: in `rt::bake_cut`'s words; either
// `BAKE_NONE`. `first`: its first triangle's `BakeTri::tri`. `paint`: in `rt::bake_paint`'s
// words, or `PAINT_NONE`.
struct BakeRun {
    albedo: vec3<f32>,
    flags: u32,
    emission: vec3<f32>,
    emitter: u32,
    opacity: f32,
    cutoff: f32,
    cut: u32,
    first: u32,
    paint: u32,
    pad_a: u32,
    pad_b: u32,
    pad_c: u32,
};

struct BakeCorner {
    normal: vec3<f32>,
    color: u32,
};

// `t` from the ray's origin, not from `t_min`; a miss has `at == BAKE_NONE`.
struct BakeHit {
    t: f32,
    at: u32,
    bary: vec2<f32>,
};

@group(1) @binding(0) var<uniform> bake_header: BakeHeader;
@group(1) @binding(1) var<storage, read> bake_nodes: array<BakeNode>;
@group(1) @binding(2) var<storage, read> bake_tris: array<BakeTri>;
@group(1) @binding(3) var<storage, read> bake_runs: array<BakeRun>;
// Three per triangle, in `bake_tris`' order.
@group(1) @binding(4) var<storage, read> bake_corners: array<BakeCorner>;

fn bake_enters(o: vec3<f32>, inv: vec3<f32>, node: BakeNode, reach: f32) -> f32 {
    let t1 = (node.lo - o) * inv;
    let t2 = (node.hi - o) * inv;
    let near = max(max(max(min(t1.x, t2.x), min(t1.y, t2.y)), min(t1.z, t2.z)), 0.0);
    let far = min(min(min(max(t1.x, t2.x), max(t1.y, t2.y)), max(t1.z, t2.z)), reach);
    return select(3.4e38, near, near <= far);
}

// Moller-Trumbore, both faces: x t, yz barycentrics, or x -1.
fn bake_triangle(o: vec3<f32>, d: vec3<f32>, tri: BakeTri, reach: f32) -> vec3<f32> {
    let e1 = tri.b - tri.a;
    let e2 = tri.c - tri.a;
    let p = cross(d, e2);
    let det = dot(e1, p);
    if det == 0.0 {
        return vec3<f32>(-1.0);
    }
    let inv = 1.0 / det;
    let s = o - tri.a;
    let u = dot(s, p) * inv;
    let q = cross(s, e1);
    let v = dot(d, q) * inv;
    let t = dot(e2, q) * inv;
    let inside = u >= 0.0 && v >= 0.0 && u + v <= 1.0;
    return select(vec3<f32>(-1.0), vec3<f32>(t, u, v), inside && t > 0.0 && t < reach);
}

fn bake_hole(tri: BakeTri, bary: vec2<f32>) -> bool {
    if (tri.word & BAKE_CUT) == 0u {
        return false;
    }
    let run = bake_runs[tri.word & BAKE_RUN];
    return cut_open(run.cut, tri.tri - run.first, run.cutoff, bary);
}

// `lamp`: a shadow ray's light, whose own mesh it passes, else `BAKE_LAMPLESS`.
fn bake_walk(origin: vec3<f32>, d: vec3<f32>, t_min: f32, t_max: f32, need: u32, any: bool, lamp: u32) -> BakeHit {
    let o = origin + d * t_min;
    var hit = BakeHit(t_max - t_min, BAKE_NONE, vec2<f32>(0.0));
    if bake_header.root == BAKE_NONE {
        return BakeHit(t_max, BAKE_NONE, vec2<f32>(0.0));
    }
    let inv = 1.0 / select(d, vec3<f32>(1e-30), abs(d) < vec3<f32>(1e-30));
    var stack: array<u32, BAKE_STACK>;
    var sp = 0u;
    var at = bake_header.root;
    loop {
        let n = bake_nodes[at];
        var next = BAKE_NONE;
        if bake_enters(o, inv, n, hit.t) < 3.0e38 {
            if n.count == 0u {
                let tl = bake_enters(o, inv, bake_nodes[n.first], hit.t);
                let tr = bake_enters(o, inv, bake_nodes[n.first + 1u], hit.t);
                let near = select(n.first + 1u, n.first, tl <= tr);
                if max(tl, tr) < 3.0e38 && sp < BAKE_STACK {
                    stack[sp] = select(n.first, n.first + 1u, tl <= tr);
                    sp += 1u;
                }
                if min(tl, tr) < 3.0e38 {
                    next = near;
                }
            } else {
                for (var k = n.first; k < n.first + n.count; k++) {
                    let tri = bake_tris[k];
                    if (tri.word & need) == 0u || tri.lamp == lamp {
                        continue;
                    }
                    let found = bake_triangle(o, d, tri, hit.t);
                    if found.x > 0.0 && !bake_hole(tri, found.yz) {
                        hit = BakeHit(found.x, k, found.yz);
                        if any {
                            return BakeHit(hit.t + t_min, k, hit.bary);
                        }
                    }
                }
            }
        }
        if next == BAKE_NONE {
            if sp == 0u {
                break;
            }
            sp -= 1u;
            next = stack[sp];
        }
        at = next;
    }
    return BakeHit(hit.t + t_min, hit.at, hit.bary);
}

// The closest seen triangle between `t_min` and `t_max` along `d`, as a bounce ray finds it.
fn bake_closest(o: vec3<f32>, d: vec3<f32>, t_min: f32, t_max: f32) -> BakeHit {
    return bake_walk(o, d, t_min, t_max, BAKE_SEEN, false, BAKE_LAMPLESS);
}

fn bake_hidden(o: vec3<f32>, d: vec3<f32>, t_min: f32, t_max: f32) -> bool {
    return bake_walk(o, d, t_min, t_max, BAKE_SEEN, true, BAKE_LAMPLESS).at != BAKE_NONE;
}

// `Rays::shaded`.
fn bake_shaded(lamp: u32, o: vec3<f32>, d: vec3<f32>, t_min: f32, t_max: f32) -> bool {
    return bake_walk(o, d, t_min, t_max, BAKE_BLOCKS, true, lamp).at != BAKE_NONE;
}

fn bake_triangle_of(hit: BakeHit) -> u32 {
    return bake_tris[hit.at].tri;
}

fn bake_run_of(hit: BakeHit) -> BakeRun {
    return bake_runs[bake_tris[hit.at].word & BAKE_RUN];
}

// Unnormalized.
fn bake_face_of(hit: BakeHit) -> vec3<f32> {
    let tri = bake_tris[hit.at];
    return cross(tri.b - tri.a, tri.c - tri.a);
}

// `Tracer::side`, 0 for its `None`.
fn bake_side(hit: BakeHit, dir: vec3<f32>) -> f32 {
    let along = dot(bake_face_of(hit), dir);
    if along >= 0.0 {
        let two_sided = (bake_run_of(hit).flags & RUN_TWO_SIDED) != 0u;
        return select(0.0, -1.0, two_sided && along > 0.0);
    }
    return 1.0;
}

fn bake_corner_normal(at: u32, corner: u32) -> vec3<f32> {
    return bake_corners[at * 3u + corner].normal;
}

fn bake_corner_color(at: u32, corner: u32) -> vec4<f32> {
    return unpack4x8unorm(bake_corners[at * 3u + corner].color);
}

fn bake_colour(at: u32, bary: vec2<f32>, vertices: vec3<f32>) -> vec3<f32> {
    let run = bake_runs[bake_tris[at].word & BAKE_RUN];
    if run.paint != PAINT_NONE {
        return paint_albedo(run.paint, bake_tris[at].tri - run.first, bary);
    }
    return run.albedo * vertices;
}

fn bake_albedo_of(hit: BakeHit) -> vec3<f32> {
    let w = vec3<f32>(1.0 - hit.bary.x - hit.bary.y, hit.bary.x, hit.bary.y);
    let color = w.x * bake_corner_color(hit.at, 0u) + w.y * bake_corner_color(hit.at, 1u)
        + w.z * bake_corner_color(hit.at, 2u);
    return bake_colour(hit.at, hit.bary, color.rgb);
}

// `glam::Vec3::try_normalize`: `ok` false for a zero or non-finite length.
struct BakeUnit {
    ok: bool,
    v: vec3<f32>,
};

fn bake_try_normalize(v: vec3<f32>) -> BakeUnit {
    let rcp = 1.0 / length(v);
    let ok = rcp > 0.0 && rcp <= 3.40282347e38;
    return BakeUnit(ok, select(vec3<f32>(0.0), v * rcp, ok));
}

// The hit's shading normal, `Tracer::surface`'s: the vertex normals by the barycentrics,
// else the face's, else up.
fn bake_normal_of(hit: BakeHit) -> vec3<f32> {
    let w = vec3<f32>(1.0 - hit.bary.x - hit.bary.y, hit.bary.x, hit.bary.y);
    let n = w.x * bake_corner_normal(hit.at, 0u) + w.y * bake_corner_normal(hit.at, 1u)
        + w.z * bake_corner_normal(hit.at, 2u);
    let shading = bake_try_normalize(n);
    if shading.ok {
        return shading.v;
    }
    let face = bake_try_normalize(bake_face_of(hit));
    return select(vec3<f32>(0.0, 1.0, 0.0), face.v, face.ok);
}

fn bake_point_of(hit: BakeHit) -> vec3<f32> {
    let tri = bake_tris[hit.at];
    return tri.a + (tri.b - tri.a) * hit.bary.x + (tri.c - tri.a) * hit.bary.y;
}
