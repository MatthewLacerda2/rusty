#define_import_path surface_cache::bounce

// Light past its first bounce, whose mean is kept apart from `Patch::light`: a room filling with
// bounces is no light that changed.

#import lighting::sh::sh1_irradiance
#import rt::shade::Lit
#import surface_cache::cache::cache
#import surface_cache::held::{before, held_at}
#import surface_cache::patch::{Landed, offered, Patch, trust}
#import surface_cache::rings::ring_at
#import surface_cache::tint::sum_of

@group(1) @binding(1) var<storage, read_write> landed: array<Landed>;

// The most a surface sends back of what it reads, so a closed white room settles.
const MOST: f32 = 0.9;

struct Bounced {
    light: vec3<f32>,
    // What it gained since the frame before.
    moved: vec3<f32>,
    // The patch's `stirred`.
    stirred: f32,
};

const NO_BOUNCE: Bounced = Bounced(vec3<f32>(0.0), vec3<f32>(0.0), 0.0);

const PASSED: f32 = 0.03;

fn passed(b: Bounced) -> bool {
    return b.stirred > PASSED || sum_of(abs(b.moved)) > PASSED * sum_of(b.light);
}

// Nothing where no patch answers. `slot`: the ray's own patch, which asks for one there: past the
// innermost ring in the next one's larger cells, or what no camera sees would fill the pool.
fn bounced(slot: u32, hit: Lit) -> Bounced {
    let at = hit.p - cache.origin.xyz;
    let ring = ring_at(at);
    if (hit.paged || all(hit.albedo <= vec3<f32>(0.0)) || cache.screen.w < 2.0) {
        return NO_BOUNCE;
    }
    var held = held_at(ring, at, hit.n);
    if (held.slot == 0u) {
        let asked = select(min(ring + 1u, cache.rings - 1u), 0u, ring == 0u);
        held = held_at(ring + 1u, at, hit.n);
        if (held.slot == 0u || asked == 0u) {
            landed[slot].position = at;
            landed[slot].normal = hit.n;
            landed[slot].ring = asked;
        }
    }
    if (held.slot == 0u) {
        return NO_BOUNCE;
    }
    atomicStore(&landed[held.slot - 1u].met, cache.frame);
    let p = before[held.slot - 1u];
    let back = min(hit.albedo, vec3<f32>(MOST)) * held.share;
    if (cache.screen.w < 3.0) {
        return Bounced(back * sh1_irradiance(p.light, hit.n) * trust(p), vec3<f32>(0.0), 0.0);
    }
    return Bounced(back * offered(p, hit.n), back * p.moved, p.stirred);
}

// The mean leans on its latest frames by this: the patches it reads are still growing.
const HASTE: f32 = 4.0;
const LEAST: f32 = 1.0 / 256.0;
// Frames it stands for once the recent parts from it: a quarter is then the next's.
const RESTART: f32 = 12.0;
// The share of the light read that changed, from which its mean starts over. Never told by gains:
// patches would stir each other for ever.
const STIRRED: f32 = 0.1;
// `rays.wgsl`'s.
const NOISE: f32 = 4.0;
const SAME: f32 = 0.02;
// Light no eye sees. A mean that faded from here down has no ratio to go by: squared, it overflows.
const DARK: f32 = 1e-4;

// `moved`: what the patches it reads gained, which its mean gains at once, or light would creep
// from bounce to bounce.
fn keep_bounce(p: ptr<function, Patch>, light: array<vec4<f32>, 3>, moved: array<vec4<f32>, 3>) {
    let held = (*p).bounce_frames;
    let slow = max(HASTE / (held + HASTE), LEAST);
    let quick = max(1.0 / (held + 1.0), cache.blend);
    let one = vec3<f32>(1.0);
    let whole = dot(sh1_irradiance((*p).bounce, (*p).normal), one);
    // Where few rays find the light, their gains are noise.
    let noise = sqrt(max((*p).bounce_variance, 0.0) * LEAST * 0.5);
    let heeded = 1.0 - smoothstep(0.2, 0.6, select(1.0, noise / whole, whole > DARK));
    for (var c = 0u; c < 3u; c++) {
        (*p).bounce[c] += moved[c] * heeded;
    }
    // What it is measured against moves with it.
    let by = select(1.0, dot(sh1_irradiance((*p).bounce, (*p).normal), one) / whole, whole > DARK);
    (*p).bounce_recent *= by;
    (*p).bounce_variance *= by * by;
    for (var c = 0u; c < 3u; c++) {
        (*p).bounce[c] = mix((*p).bounce[c], light[c], slow);
    }
    let now = dot(sh1_irradiance(light, (*p).normal), one);
    let off = now - (*p).bounce_recent;
    let recent = (*p).bounce_recent + off * quick;
    let variance = mix((*p).bounce_variance, off * (now - recent), max(1.0 / (held + 1.0), cache.blend * 0.25));
    let mean = sqrt(max(variance, 0.0) * cache.blend / (2.0 - cache.blend));
    let settled = dot(sh1_irradiance((*p).bounce, (*p).normal), one);
    var frames = min(held + 1.0, HASTE / LEAST);
    if ((*p).stirred > STIRRED || abs(recent - settled) > mean * NOISE + settled * SAME + DARK) {
        frames = min(frames, RESTART);
    }
    (*p).bounce_recent = recent;
    (*p).bounce_variance = variance;
    (*p).bounce_frames = frames;
}
