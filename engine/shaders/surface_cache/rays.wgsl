// The surface cache's light: each held patch traces a few rays over its hemisphere, a hit giving
// back what the lights and its own glow send (`rt::shade`) and a miss the sky's ambient, and
// blends them into what it keeps: a short mean that follows a change, and a long one, still where
// nothing changes, that takes the short one's place once the two part by more than the noise.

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
// A hit is read over this many metres a metre of the ray: the share of the hemisphere it
// stands for.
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

// The `i`th of a patch's rays: a uniform hemisphere on Roberts' R2 sequence, whose steps, as
// fractions of 2^32, wrap exactly.
fn direction(seed: vec2<u32>, i: u32, tb: mat2x3<f32>, n: vec3<f32>) -> vec3<f32> {
    let u = vec2<f32>((seed + i * vec2<u32>(3242174889u, 2447445414u)) >> vec2<u32>(8u)) / 16777216.0;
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

fn keep(slot: u32, was: Patch, light: array<vec4<f32>, 3>) {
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
    // Held short of the wrap, which would start the patch over.
    p.blended = select(p.blended + 1u, 1u << 16u, p.blended >= (1u << 28u));
    let mean = sqrt(max(p.variance.rgb, vec3<f32>(0.0)) * cache.blend / (2.0 - cache.blend));
    p.variance.w = max(was.variance.w - 1.0, 0.0);
    if (any(abs(recent - settled) > mean * NOISE + settled * SAME + 1e-4)) {
        p.variance.w = CHANGE;
    }
    if (p.variance.w > 0.0) {
        p.light = p.recent;
        // As many frames as an even mean of the recent light's weight.
        p.blended = min(p.blended, u32(2.0 / cache.blend));
    }
    patches[slot].light = p.light;
    patches[slot].recent = p.recent;
    patches[slot].variance = p.variance;
    patches[slot].blended = p.blended;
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
    var light = array<vec4<f32>, 3>();
    for (var i = 0u; i < cache.rays; i++) {
        let d = direction(seed, p.blended * cache.rays + i, tb, p.normal);
        let c = gathered(origin, d);
        let basis = sh1_light(d) / f32(cache.rays);
        light[0] += basis * c.r;
        light[1] += basis * c.g;
        light[2] += basis * c.b;
    }
    keep(id.x, p, light);
}
