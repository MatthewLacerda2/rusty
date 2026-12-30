#define_import_path surface_cache::lamps

// Point, spot and Area lights at a ray's hit: a few, picked by how much each could light it. A ray
// traced again picks the same.

#import common::{local_light_radiance, LocalLight, PI}
#import rt::shade::RAY_OFFSET
#import rt::trace::trace_any
#import surface_cache::random::{chance, pcg}

// Mirrors `surface_cache::lamps::Lamp`.
struct Lamp {
    light: LocalLight,
    // Its entity's.
    id: u32,
    casts: u32,
    // A small glowing object's reach about its middle, its `id` then its slot; 0 for a lamp.
    radius: f32,
    spare: u32,
};

struct Cells {
    // By level, the next's cells twice as long: xyz the least cell, w: how many along each axis.
    corners: array<vec4<i32>, 2>,
    // Metres, the first level's.
    size: f32,
    // The lists' first word.
    first: u32,
    spare: vec2<u32>,
    // Each lamp's place and range (a glow's radius), all a walk need read. Then where each cell's
    // lamps start, then its glows; then all by cell.
    words: array<vec4<u32>>,
};

@group(1) @binding(4) var<storage, read> lamps: array<Lamp>;
@group(1) @binding(5) var<storage, read> lamp_cells: Cells;

const PICKS: u32 = 2u;
// Metres: a lamp nearer a surface lights it as from here, or a rare ray would flash.
const NEAR: f32 = 0.25;
// Mirrors `atlas::plan::near_plane`.
const BULB: f32 = 0.05;

fn cell_at(level: u32, p: vec3<f32>) -> vec3<i32> {
    let size = lamp_cells.size * f32(1u << level);
    return vec3<i32>(floor(p / size)) - lamp_cells.corners[level].xyz;
}

fn inside(cell: vec3<i32>, across: i32) -> bool {
    return all(cell >= vec3<i32>(0)) && all(cell < vec3<i32>(across));
}

// `lamps::Lists`' order.
const LAMPS: u32 = 0u;
const GLOWS: u32 = 1u;

fn word(at: u32) -> u32 {
    return lamp_cells.words[at >> 2u][at & 3u];
}

fn sphere_of(index: u32) -> vec4<f32> {
    return bitcast<vec4<f32>>(lamp_cells.words[index]);
}

// `p`'s cell's of `kind`: from, and up to.
fn list_at(p: vec3<f32>, kind: u32) -> vec2<u32> {
    let across = lamp_cells.corners[0].w;
    let near = inside(cell_at(0u, p), across);
    let level = select(1u, 0u, near);
    let cell = cell_at(level, p);
    if (!inside(cell, across)) {
        return vec2<u32>(0u);
    }
    let at = (((i32(level) * across + cell.z) * across) + cell.y) * across + cell.x;
    let first = lamp_cells.first + u32(at) * 2u + kind;
    return vec2<u32>(word(first), word(first + 1u));
}

// `sent` is 0, whatever the lamp's kind: each lights a hit as from its middle.
fn unlit(sphere: vec4<f32>, p: vec3<f32>, n: vec3<f32>) -> bool {
    let to = sphere.xyz - p;
    return length(to) >= sphere.w || dot(n, to) <= 0.0;
}

fn sent(lamp: Lamp, p: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    let to = lamp.light.position - p;
    let facing = max(dot(n, to) / max(length(to), 1e-6), 0.0);
    return local_light_radiance(lamp.light, p, NEAR) * facing / PI;
}

fn reaches(lamp: Lamp, p: vec3<f32>, n: vec3<f32>) -> bool {
    if (lamp.casts == 0u) {
        return true;
    }
    let from_p = p + n * RAY_OFFSET;
    let to = lamp.light.position - from_p;
    let far = length(to);
    let reach = far - min(BULB, lamp.light.range * 0.5);
    return reach <= 0.0 || !trace_any(from_p, to / far, reach);
}

// E / pi at `p` of its cell's lamps (`lamps::LISTED` at most), a shadow ray each: where a pick
// would show as a dot. `paged`: one baked into the surface's page is left out.
fn every_lamps_light(p: vec3<f32>, n: vec3<f32>, paged: bool) -> vec3<f32> {
    let list = list_at(p, LAMPS);
    var light = vec3<f32>(0.0);
    for (var i = list.x; i < list.y; i++) {
        let index = word(i);
        if (unlit(sphere_of(index), p, n)) {
            continue;
        }
        let lamp = lamps[index];
        if (paged && lamp.light.baked > 0.5) {
            continue;
        }
        let c = sent(lamp, p, n);
        if (any(c > vec3<f32>(0.0)) && reaches(lamp, p, n)) {
            light += c;
        }
    }
    return light;
}

// `every_lamps_light` by a few of them, picked.
fn lamp_light(p: vec3<f32>, n: vec3<f32>, paged: bool, ray: vec2<u32>) -> vec3<f32> {
    let list = list_at(p, LAMPS);
    // Each pick a race the brighter win more often, by lamp: one gone changes no other's.
    var picked = array<u32, PICKS>();
    var least = array<f32, PICKS>(3.4e38, 3.4e38);
    var share = array<f32, PICKS>();
    var all = 0.0;
    for (var i = list.x; i < list.y; i++) {
        let index = word(i);
        if (unlit(sphere_of(index), p, n)) {
            continue;
        }
        let lamp = lamps[index];
        if (paged && lamp.light.baked > 0.5) {
            continue;
        }
        let c = sent(lamp, p, n);
        let own = c.r + c.g + c.b;
        if (own <= 0.0) {
            continue;
        }
        all += own;
        for (var k = 0u; k < PICKS; k++) {
            let time = -log(1.0 - chance(ray, pcg(lamp.id * PICKS + k))) / own;
            if (time < least[k]) {
                least[k] = time;
                picked[k] = index;
                share[k] = own;
            }
        }
    }
    if (all <= 0.0) {
        return vec3<f32>(0.0);
    }
    var light = vec3<f32>(0.0);
    var lit = false;
    for (var k = 0u; k < PICKS; k++) {
        let lamp = lamps[picked[k]];
        if (k == 0u || picked[k] != picked[0]) {
            lit = reaches(lamp, p, n);
        }
        light += sent(lamp, p, n) * (all / share[k] * f32(lit) / f32(PICKS));
    }
    return light;
}
