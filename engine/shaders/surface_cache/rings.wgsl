#define_import_path surface_cache::rings

// Where a patch belongs: one side of a cell of a world grid, found through a table over the cells
// around the camera, which wraps as it moves. The grids nest in rings, each of cells twice as long
// as those of the ring inside it.

#import surface_cache::cache::cache

const NONE: u32 = 0xffffffffu;

const RINGS: u32 = 4u;
const SIDES: u32 = 6u;

struct Key {
    cell: vec3<i32>,
    // Its ring's number times `SIDES`, and the side.
    side: u32,
};

fn ring_of(side: u32) -> u32 {
    return side / SIDES;
}

// Metres along a cell of the ring.
fn cell_size(ring: u32) -> f32 {
    return cache.eye.w * f32(1u << ring);
}

// Cells at a ring's edge over which it gives way to the next, and the last to the fallback.
const BAND: f32 = 6.0;

// How far `at` is the ring's: 1 up to its band, 0 past it. Two cells short of its last, so that
// where it is more, every cell a gather reads is in the region.
fn share_of(ring: u32, at: vec3<f32>) -> f32 {
    let away = abs(at - (cache.eye.xyz - cache.origin.xyz)) / cell_size(ring);
    let left = f32(cache.corners[ring].w / 2 - 2) - max(away.x, max(away.y, away.z));
    return saturate(left / BAND);
}

// The finest that reaches `at`; the last where none does.
fn ring_at(at: vec3<f32>) -> u32 {
    for (var ring = 0u; ring + 1u < RINGS; ring++) {
        if (share_of(ring, at) > 0.0) {
            return ring;
        }
    }
    return RINGS - 1u;
}

// 0 to 5: +x -x +y -y +z -z.
fn side_of(n: vec3<f32>) -> u32 {
    let a = abs(n);
    var axis = 2u;
    if (a.x >= a.y && a.x >= a.z) {
        axis = 0u;
    } else if (a.y >= a.z) {
        axis = 1u;
    }
    return axis * 2u + u32(n[axis] < 0.0);
}

// Cells off the surface it is read at: floors on boundaries would else fall either way.
const OFF_SURFACE: f32 = 0.25;

fn key_in(ring: u32, position: vec3<f32>, n: vec3<f32>) -> Key {
    let cell = vec3<i32>(floor(position / cell_size(ring) + n * OFF_SURFACE));
    return Key(cell, ring * SIDES + side_of(n));
}

fn key_at(position: vec3<f32>, n: vec3<f32>) -> Key {
    return key_in(ring_at(position), position, n);
}

// `NONE` outside its ring's region.
fn entry_of(k: Key) -> u32 {
    let corner = cache.corners[ring_of(k.side)];
    let across = corner.w;
    let at = k.cell - corner.xyz;
    if (any(at < vec3<i32>(0)) || any(at >= vec3<i32>(across))) {
        return NONE;
    }
    let w = vec3<u32>(k.cell & vec3<i32>(across - 1));
    let n = u32(across);
    return ((w.z * n + w.y) * n + w.x) * (SIDES * RINGS) + k.side;
}
