// The surface cache's light: each held patch blends a few rays into a short mean that follows a
// change and a long, still one that lights the surface. The short takes the long's place once the
// two part by more than the noise, or a ray traced again (`watch`) brings something else.

#import lighting::ambient::ambient_incoming
#import lighting::screen_space::tangents
#import lighting::sh::{sh1_irradiance, sh1_light}
#import numeric::finite3
#import rt::shade::{rays_lighting, shade_diffuse, RAY_OFFSET}
#import rt::trace::{hit_found, trace_closest}
#import surface_cache::cache::{cache, kept, Patch}

@group(1) @binding(0) var<storage, read_write> patches: array<Patch>;

// Metres: past any level's far wall.
const REACH: f32 = 10000.0;
// Metres a hit is read over, by the ray's.
const CONE: f32 = 1.0;

// PCG (Jarzynski and Olano 2020).
fn pcg(v: u32) -> u32 {
    let s = v * 747796405u + 2891336453u;
    let w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u;
    return (w >> 22u) ^ w;
}

// By the patch's cell and side, never its slot.
fn seed_of(cell: vec3<i32>, side: u32) -> vec2<u32> {
    let c = vec3<u32>(cell);
    let a = pcg(c.x + pcg(c.y + pcg(c.z + pcg(side))));
    return vec2<u32>(a, pcg(a));
}

// Roberts' R2 sequence, as fractions of 2^32, whose steps wrap exactly.
fn sequence(seed: vec2<u32>, i: u32) -> vec2<u32> {
    return seed + i * vec2<u32>(3242174889u, 2447445414u);
}

fn direction(at: vec2<u32>, tb: mat2x3<f32>, n: vec3<f32>) -> vec3<f32> {
    let u = vec2<f32>(at >> vec2<u32>(8u)) / 16777216.0;
    let phi = u.x * 6.2831853;
    let across = sqrt(max(1.0 - u.y * u.y, 0.0));
    return tb[0] * (cos(phi) * across) + tb[1] * (sin(phi) * across) + n * u.y;
}

fn gathered(origin: vec3<f32>, d: vec3<f32>) -> vec3<f32> {
    let hit = trace_closest(origin, d, REACH);
    if (!hit_found(hit)) {
        return ambient_incoming(rays_lighting.ambient, d);
    }
    let c = shade_diffuse(hit, origin, d, hit.t * CONE);
    // A NaN or an infinity would stay in the patch.
    return select(vec3<f32>(0.0), c, finite3(c));
}

// Deviations of the recent light's mean the settled may stand off by.
const NOISE: f32 = 4.0;
// A share of the settled light, never a change.
const SAME: f32 = 0.02;
// Frames a change is followed for: all but 4% of it.
const CHANGE: f32 = 30.0;

fn brought(c: vec3<f32>, d: vec3<f32>, n: vec3<f32>) -> f32 {
    return (c.r + c.g + c.b) * dot(sh1_light(d), vec4<f32>(1.0, n));
}

// Likewise of a watched ray's.
const ALIKE: f32 = 0.1;

// Whether a quarter's watched ray, traced again, brings something else, as no still scene's does.
fn watch(p: ptr<function, Patch>, quarter: u32, origin: vec3<f32>, seed: vec2<u32>, tb: mat2x3<f32>) -> bool {
    let was = (*p).brought[quarter];
    if (was <= 0.0) {
        return false;
    }
    let n = (*p).normal;
    let d = direction(sequence(seed, (*p).watched[quarter]), tb, n);
    let now = brought(gathered(origin, d), d, n);
    let settled = sh1_irradiance((*p).light, n);
    // Were its whole quarter to change.
    let most = abs(now - was) * 0.25;
    if (abs(now - was) <= was * ALIKE || most <= (settled.r + settled.g + settled.b) * SAME) {
        return false;
    }
    (*p).brought[quarter] = now;
    return true;
}

fn keep(slot: u32, was: Patch, light: array<vec4<f32>, 3>, changed: bool) {
    var p = was;
    let even = 1.0 / f32(p.blended + 1u);
    let quick = max(even, cache.blend);
    let slow = max(even, cache.screen.z);
    let now = sh1_irradiance(light, p.normal);
    let off = now - sh1_irradiance(p.recent, p.normal);
    for (var c = 0u; c < 3u; c++) {
        p.recent[c] = mix(p.recent[c], light[c], quick);
        p.light[c] = mix(p.light[c], light[c], slow);
    }
    let recent = sh1_irradiance(p.recent, p.normal);
    let settled = sh1_irradiance(p.light, p.normal);
    p.variance = vec4<f32>(mix(p.variance.rgb, off * (now - recent), max(even, cache.blend * 0.25)), 0.0);
    // Short of the wrap, which would start it over.
    p.blended = select(p.blended + 1u, 1u << 16u, p.blended >= (1u << 28u));
    let mean = sqrt(max(p.variance.rgb, vec3<f32>(0.0)) * cache.blend / (2.0 - cache.blend));
    p.variance.w = max(was.variance.w - 1.0, 0.0);
    if (changed || any(abs(recent - settled) > mean * NOISE + settled * SAME + 1e-4)) {
        p.variance.w = CHANGE;
    }
    if (p.variance.w > 0.0) {
        p.light = p.recent;
        p.blended = min(p.blended, u32(2.0 / cache.blend));
    }
    patches[slot].light = p.light;
    patches[slot].recent = p.recent;
    patches[slot].variance = p.variance;
    patches[slot].blended = p.blended;
    patches[slot].watched = p.watched;
    patches[slot].brought = p.brought;
}

@compute @workgroup_size(64)
fn cs_ray(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= arrayLength(&patches)) {
        return;
    }
    var p = patches[id.x];
    if (!kept(p.seen)) {
        return;
    }
    let tb = tangents(p.normal);
    let origin = p.position + cache.origin.xyz + p.normal * RAY_OFFSET;
    let seed = seed_of(p.cell, p.side);
    // In turns, but where a brighter ray was met first: a source grown brighter would else go
    // unseen.
    var turn = cache.frame & 3u;
    var brighter = 0.0;
    var brightest = 0u;
    var light = array<vec4<f32>, 3>();
    for (var i = 0u; i < cache.rays; i++) {
        // Not by `blended`, which a change holds still.
        let number = cache.frame * cache.rays + i;
        let at = sequence(seed, number);
        let d = direction(at, tb, p.normal);
        let c = gathered(origin, d);
        let own = brought(c, d, p.normal);
        let quarter = at.x >> 30u;
        if (own > max(p.brought[quarter], brighter)) {
            turn = quarter;
            brighter = own;
            brightest = number;
        }
        let basis = sh1_light(d) / f32(cache.rays);
        light[0] += basis * c.r;
        light[1] += basis * c.g;
        light[2] += basis * c.b;
    }
    let changed = watch(&p, turn, origin, seed, tb);
    if (brighter > p.brought[turn]) {
        p.watched[turn] = brightest;
        p.brought[turn] = brighter;
    }
    keep(id.x, p, light, changed);
}
