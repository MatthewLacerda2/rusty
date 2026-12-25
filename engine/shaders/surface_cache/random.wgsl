#define_import_path surface_cache::random

// PCG (Jarzynski and Olano 2020).
fn pcg(v: u32) -> u32 {
    let s = v * 747796405u + 2891336453u;
    let w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u;
    return (w >> 22u) ^ w;
}

// From 0 up to 1.
fn chance(key: vec2<u32>, salt: u32) -> f32 {
    return f32(pcg(key.x + pcg(key.y + salt)) >> 8u) / 16777216.0;
}
