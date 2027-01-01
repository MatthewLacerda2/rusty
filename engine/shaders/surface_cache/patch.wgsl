#define_import_path surface_cache::patch

// What a patch keeps, and how far to believe it. Lights: L1 irradiance over pi, a channel
// each.

#import lighting::sh::sh1_irradiance
#import surface_cache::cache::cache
#import surface_cache::rings::{Key, SIDES}
#import surface_cache::walls::{UNTRACED, WAYS}

struct Patch {
    position: vec3<f32>,
    // The last frame in view, 0 never.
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
    // By quarter of the hemisphere: its brightest ray's number, tint, and all its like bring.
    watched: vec4<u32>,
    brought: vec4<u32>,
    carried: vec4<f32>,
    // A dimmer ray's.
    dimmer: vec2<u32>,
    // The last frame a ray landed on it.
    met: u32,
    // What small glows would bring, none hidden.
    glows: f32,
    bounce: array<vec4<f32>, 3>,
    // As `light`'s, summed over channels.
    bounce_recent: f32,
    bounce_variance: f32,
    bounce_frames: f32,
    // Of `light`, the small glows'.
    glowed: f32,
    // What `offered` gained last frame.
    moved: vec3<f32>,
    // Another surface's in its cell and side: a slot + 1, 0 for none.
    next: u32,
    // `walls.wgsl`.
    walls: vec4<u32>,
    // The share of its light that changed of late.
    stirred: f32,
};

// Surfaces told apart in one side of a cell.
const CHAIN: u32 = 6u;

// By slot: whether it was met, and where a ray of its own found no patch.
struct Landed {
    position: vec3<f32>,
    // The frame.
    met: atomic<u32>,
    // Zero for none.
    normal: vec3<f32>,
    // To make it in.
    ring: u32,
    // The last frame a pixel read it.
    seen: atomic<u32>,
};

fn kept(seen: u32) -> bool {
    return seen != 0u && cache.frame - seen <= cache.keep;
}

fn alive(p: Patch) -> bool {
    return kept(max(p.seen, p.met));
}

// Frames between turns.
const IDLE: u32 = 4u;

fn idles(p: Patch) -> bool {
    return !kept(p.seen) && p.side >= (max(cache.rings, 3u) - 2u) * SIDES;
}

fn untraced(p: Patch) -> bool {
    return p.walls.x == UNTRACED;
}

fn skips(p: Patch) -> bool {
    return idles(p) && turn_of(p) % IDLE != 0u && !untraced(p);
}

fn pause(p: Patch) -> u32 {
    return select(IDLE, 2u, kept(p.seen));
}

fn turn_of(p: Patch) -> u32 {
    return cache.frame + u32(p.cell.x + 2 * p.cell.y + 3 * p.cell.z);
}

// Of new directions.
fn rays_of(p: Patch) -> u32 {
    return select(max(cache.rays / 2u, 1u), cache.rays, kept(p.seen) && p.side < SIDES);
}

// Ways it looks along for walls: all at first, then one a turn.
fn looks(p: Patch) -> u32 {
    let due = turn_of(p) % pause(p) == 0u;
    return select(u32(due), WAYS, untraced(p));
}

// An entry outlives its patch.
fn belongs(p: Patch, k: Key) -> bool {
    return p.side == k.side && all(p.cell == k.cell);
}

// Frames past its first at which it weighs its whole.
const TRUSTED: f32 = 8.0;

fn trust(p: Patch) -> f32 {
    return saturate((f32(p.blended) - 1.0) / TRUSTED);
}

fn shown(p: Patch, n: vec3<f32>) -> vec3<f32> {
    return sh1_irradiance(p.light, n) + sh1_irradiance(p.bounce, n);
}

fn luma_bands(p: Patch) -> vec4<f32> {
    let luma = vec3<f32>(0.2126, 0.7152, 0.0722);
    return luma.r * (p.light[0] + p.bounce[0]) + luma.g * (p.light[1] + p.bounce[1]) + luma.b * (p.light[2] + p.bounce[2]);
}

// What a ray's hit reads.
fn offered(p: Patch, n: vec3<f32>) -> vec3<f32> {
    return shown(p, n) * trust(p);
}
