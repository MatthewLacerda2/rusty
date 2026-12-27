#define_import_path surface_cache::lamps

// Point, spot and Area lights at a ray's hit: a few of those that reach it, each picked by how
// much it could light it. A ray traced again picks the same ones.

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
    // Of each cell its first lamp's place and past its last's, then the lamps by cell.
    lists: array<u32>,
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

// Where the lamps that reach `p` are listed, and where they end.
fn list_at(p: vec3<f32>) -> vec2<u32> {
    let across = lamp_cells.corners[0].w;
    let near = inside(cell_at(0u, p), across);
    let level = select(1u, 0u, near);
    let cell = cell_at(level, p);
    if (!inside(cell, across)) {
        return vec2<u32>(0u);
    }
    let at = (((i32(level) * across + cell.z) * across) + cell.y) * across + cell.x;
    return vec2<u32>(lamp_cells.lists[u32(at)], lamp_cells.lists[u32(at) + 1u]);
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

// E / pi at `p`. `paged`: a lamp baked into its page is left out. `still`, where a pick would
// show as a dot: all of them, shadowed by as much as the brightest `PICKS` are.
fn lamp_light(p: vec3<f32>, n: vec3<f32>, paged: bool, ray: vec2<u32>, still: bool) -> vec3<f32> {
    let list = list_at(p);
    // Each pick a race the brighter win more often, by lamp: one gone changes no other's.
    var picked = array<u32, PICKS>();
    var least = array<f32, PICKS>(3.4e38, 3.4e38);
    var share = array<f32, PICKS>();
    var all = 0.0;
    var sum = vec3<f32>(0.0);
    for (var i = list.x; i < list.y; i++) {
        let index = lamp_cells.lists[i];
        let lamp = lamps[index];
        if (lamp.radius > 0.0 || (paged && lamp.light.baked > 0.5)) {
            continue;
        }
        let c = sent(lamp, p, n);
        let own = c.r + c.g + c.b;
        if (own <= 0.0) {
            continue;
        }
        all += own;
        sum += c;
        for (var k = 0u; k < PICKS; k++) {
            let race = -log(1.0 - chance(ray, pcg(lamp.id * PICKS + k)));
            let time = select(race, 1.0, still) / own;
            if (time >= least[k]) {
                continue;
            }
            if (still && k + 1u < PICKS) {
                least[k + 1u] = least[k];
                picked[k + 1u] = picked[k];
                share[k + 1u] = share[k];
            }
            least[k] = time;
            picked[k] = index;
            share[k] = own;
            if (still) {
                break;
            }
        }
    }
    if (all <= 0.0) {
        return vec3<f32>(0.0);
    }
    var light = vec3<f32>(0.0);
    var lit = false;
    // Of the shares met, what is lit, then all.
    var open = vec2<f32>(0.0);
    for (var k = 0u; k < PICKS; k++) {
        if (share[k] <= 0.0) {
            break;
        }
        let lamp = lamps[picked[k]];
        if (k == 0u || picked[k] != picked[0]) {
            lit = reaches(lamp, p, n);
        }
        light += sent(lamp, p, n) * (all / share[k] * f32(lit) / f32(PICKS));
        open += vec2<f32>(share[k] * f32(lit), share[k]);
    }
    return select(light, sum * (open.x / open.y), still);
}
