#define_import_path surface_cache::patch

// What a patch keeps, and how far it is to be believed. Lights: L1 irradiance over pi, a channel
// each (`lighting::sh::sh1_irradiance`).

#import lighting::sh::sh1_irradiance
#import surface_cache::cache::cache
#import surface_cache::rings::{cell_size, Key, ring_of, SIDES}

struct Patch {
    position: vec3<f32>,
    // The last frame a camera saw it, 0 never.
    seen: u32,
    normal: vec3<f32>,
    // Frames of rays.
    blended: u32,
    cell: vec3<i32>,
    // `Key::side`.
    side: u32,
    // On its first bounce; `bounce` holds the rest.
    light: array<vec4<f32>, 3>,
    recent: array<vec4<f32>, 3>,
    // rgb: a frame's light about the recent, w: frames `light` holds.
    variance: vec4<f32>,
    // By quarter of the hemisphere: its brightest ray's number, light, and all its like bring.
    watched: vec4<u32>,
    brought: vec4<f32>,
    carried: vec4<f32>,
    // A dimmer ray's: number, bits.
    dimmer: vec2<u32>,
    // The last frame a ray landed on it.
    met: u32,
    // What the small glows about it would bring, none hidden.
    glows: f32,
    bounce: array<vec4<f32>, 3>,
    // Of `bounce` as `recent`, `variance` and its frames are of `light`, summed over channels.
    bounce_recent: f32,
    bounce_variance: f32,
    bounce_frames: f32,
    // Of `light`, the small glows'.
    glowed: f32,
    // rgb: what `offered` gained last frame.
    moved: vec4<f32>,
};

// By slot: whether a ray met it, and where one of its own rays found no patch.
struct Landed {
    position: vec3<f32>,
    // The frame.
    met: atomic<u32>,
    // Zero for none.
    normal: vec3<f32>,
    // To make it in.
    ring: u32,
};

fn kept(seen: u32) -> bool {
    return seen != 0u && cache.frame - seen <= cache.keep;
}

fn alive(p: Patch) -> bool {
    return kept(max(p.seen, p.met));
}

// Frames between a far, unseen patch's turns.
const IDLE: u32 = 4u;

fn idles(p: Patch) -> bool {
    return !kept(p.seen) && p.side >= 2u * SIDES;
}

// This frame's, less those traced again.
fn rays_of(p: Patch) -> u32 {
    let turn = cache.frame + u32(p.cell.x + 2 * p.cell.y + 3 * p.cell.z);
    if (idles(p) && turn % IDLE != 0u) {
        return 0u;
    }
    return select(2u, cache.rays, kept(p.seen) && p.side < SIDES);
}

// An entry outlives its patch.
fn answers(p: Patch, k: Key) -> bool {
    return alive(p) && p.side == k.side && all(p.cell == k.cell);
}

// By how much it lies on the plane at `at` and faces its way.
fn fits(p: Patch, at: vec3<f32>, n: vec3<f32>) -> f32 {
    let off = abs(dot(p.position - at, n)) / cell_size(ring_of(p.side));
    let facing = saturate(dot(p.normal, n));
    return (1.0 - smoothstep(0.5, 1.0, off)) * facing * facing;
}

// Frames past its first at which it weighs its whole: a new one is mostly noise.
const TRUSTED: f32 = 8.0;

fn trust(p: Patch) -> f32 {
    return saturate((f32(p.blended) - 1.0) / TRUSTED);
}

fn shown(p: Patch, n: vec3<f32>) -> vec3<f32> {
    return sh1_irradiance(p.light, n) + sh1_irradiance(p.bounce, n);
}

// What a ray's hit reads.
fn offered(p: Patch, n: vec3<f32>) -> vec3<f32> {
    return shown(p, n) * trust(p);
}
