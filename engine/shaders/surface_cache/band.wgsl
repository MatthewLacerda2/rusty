#define_import_path surface_cache::band

// How a ring gives way to the next, for the cache and for SSIL beside it.

// Cells at a ring's edge over which it gives way to the next, and the last to the fallback.
const BAND: f32 = 6.0;

// How far a point is a ring's: 1 up to its band, 0 past it. Two cells short of its last, so that
// where it is more, every cell a gather reads is in the region. `off`: from the eye in the ring's
// cells, `across`: how many of them it spans.
fn share_at(off: vec3<f32>, across: i32) -> f32 {
    let away = abs(off);
    let left = f32(across / 2 - 2) - max(away.x, max(away.y, away.z));
    return saturate(left / BAND);
}

// Metres along the cell that lights a point `off` from the eye, from a ring's to the next's as the
// light goes. `first`: the first ring's.
fn cell_over(off: vec3<f32>, first: f32, rings: i32, across: i32) -> f32 {
    var size = first * f32(1u << u32(rings - 1));
    for (var ring = rings - 2; ring >= 0; ring--) {
        let own = first * f32(1u << u32(ring));
        size = mix(size, own, share_at(off / own, across));
    }
    return size;
}
