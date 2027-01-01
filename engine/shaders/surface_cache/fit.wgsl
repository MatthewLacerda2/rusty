#define_import_path surface_cache::fit

// Which patches may light a point, which of them best, and which rest.

#import lighting::sh::sh1_irradiance
#import surface_cache::cache::cache
#import surface_cache::patch::{idles, Patch, turn_of, untraced}
#import surface_cache::rings::{cell_size, ring_of}
#import surface_cache::tint::{sum_of, unpack_tint}
#import surface_cache::walls::passes

// Metres between its plane and the one at `at`: none along a round surface, whose normals turn
// with it.
fn apart(p: Patch, at: vec3<f32>, n: vec3<f32>) -> f32 {
    return abs(dot(p.position - at, p.normal + n)) * 0.5;
}

// Whether no wall about it stands between.
fn open_to(p: Patch, at: vec3<f32>) -> f32 {
    return passes(p.walls, p.side, (at - p.position) / cell_size(ring_of(p.side)));
}

// By how much it lies near the plane at `at` and faces its way, with no wall between: whether it
// may light it at all.
fn fits(p: Patch, at: vec3<f32>, n: vec3<f32>) -> f32 {
    let facing = saturate(dot(p.normal, n));
    let near = 1.0 - smoothstep(0.5, 1.0, apart(p, at, n) / cell_size(ring_of(p.side)));
    return near * facing * facing * open_to(p, at);
}

// Metres off its plane at which a patch gives way to one that lies on it: a window's recess is
// 0.1 or deeper, in cells of up to 4.
const LEVEL: f32 = 0.08;

// How far it is to be preferred among those that fit.
fn level(p: Patch, at: vec3<f32>, n: vec3<f32>) -> f32 {
    let off = apart(p, at, n) / LEVEL;
    let by = 1.0 / (1.0 + off * off);
    return by * by + 1e-3;
}

// Whether it is the patch of the very surface at `at`, which else asks for one of its own.
fn suits(p: Patch, at: vec3<f32>, n: vec3<f32>) -> bool {
    return dot(p.normal, n) > 0.7 && apart(p, at, n) < 1.5 * LEVEL
        && open_to(p, at) > 0.0;
}

// Frames a woken patch's light stands for at most: it rests again at the whole.
const WOKEN: f32 = 32.0;
// Of `bounce_frames`.
const CALM: f32 = 256.0;
// Of `stirred`.
const STILL: f32 = 0.02;
// Deviations between recent and settled light, under `keep.wgsl`'s: a source few rays meet has the
// full rate from the first that does.
const NEAR: f32 = 2.5;
const SAME: f32 = 0.02;

fn woken(frames: f32) -> f32 {
    return min(frames, WOKEN);
}

// Of a ray past all its light, the brightest before it: under this, a new source.
const UNKNOWN: f32 = 0.25;

fn is_new(brighter: f32, watched: f32, shown: f32) -> bool {
    return brighter > max(watched / UNKNOWN, shown);
}

// The recent mean's deviation.
fn wander(variance: vec3<f32>) -> vec3<f32> {
    return sqrt(max(variance, vec3<f32>(0.0)) * cache.blend / (2.0 - cache.blend));
}

fn is_settled(p: Patch) -> bool {
    if (cache.rest == 1u || idles(p) || untraced(p) || p.variance.w < 1.0 / cache.screen.z || p.bounce_frames < CALM || p.stirred > STILL) {
        return false;
    }
    let long = sh1_irradiance(p.light, p.normal);
    let off = abs(sh1_irradiance(p.recent, p.normal) - long);
    return all(off <= wander(p.variance.rgb) * NEAR + long * SAME + 1e-4);
}

fn watches(p: Patch, quarter: u32) -> bool {
    return sum_of(unpack_tint(p.brought[quarter])) > 1e-6;
}

// New rays wait for its turn; a watched one wakes it, so never in the dark.
fn rests(p: Patch) -> bool {
    let lit = watches(p, 0u) || watches(p, 1u) || watches(p, 2u) || watches(p, 3u);
    return turn_of(p) % cache.rest != 0u && lit && is_settled(p);
}
