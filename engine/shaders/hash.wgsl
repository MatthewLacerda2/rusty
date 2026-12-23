// The sky's clouds and the UI blocks' noise take a cell's random value here. It hashes integers: a
// `fract(sin(·))` magnifies the last bit in which two pixels round a shared corner differently,
// which shows as hard-edged cells on some GPUs.

#define_import_path hash

// In [0, 1), exact in an `f32`: the top 24 bits. `skybox::procedural::hash` is its CPU twin.
fn cell_hash(cell: vec2<i32>) -> f32 {
    let c = bitcast<vec2<u32>>(cell);
    var h = (c.x * 0x8da6b343u) ^ (c.y * 0xd8163841u);
    h ^= h >> 13u;
    h *= 0x5bd1e995u;
    h ^= h >> 15u;
    return f32(h >> 8u) / 16777216.0;
}
