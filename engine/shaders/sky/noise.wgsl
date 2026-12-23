// The procedural sky's clouds are carved from this value noise, as fractal Brownian motion, shifted
// by their coverage; `common::procedural_sky` is the one caller.

#define_import_path sky::noise

#import hash::cell_hash

fn sky_value_noise(p: vec2<f32>) -> f32 {
    let base = floor(p);
    let i = vec2<i32>(base);
    let f = p - base;
    // Smoothstep interpolation weights for C1-continuous cells.
    let u = f * f * (3.0 - 2.0 * f);
    let a = cell_hash(i + vec2<i32>(0, 0));
    let b = cell_hash(i + vec2<i32>(1, 0));
    let c = cell_hash(i + vec2<i32>(0, 1));
    let d = cell_hash(i + vec2<i32>(1, 1));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

fn sky_fbm(p: vec2<f32>) -> f32 {
    var sum = 0.0;
    var amp = 0.5;
    var freq = p;
    for (var i = 0; i < 5; i = i + 1) {
        sum = sum + amp * sky_value_noise(freq);
        freq = freq * 2.0;
        amp = amp * 0.5;
    }
    return sum;
}

// How far `coverage` shifts the FBM before the cloud mask's ramp (0.45..0.80) carves
// it: exactly 0 at the default 0.5, -0.55 at 0 so
// even the FBM's maximum (31/32) stays under the ramp and nothing is carved, +0.8 at
// 1 so even its minimum (0) clears it and every direction is cloud.
fn cloud_shift(coverage: f32) -> f32 {
    let c = coverage - 0.5;
    return c * select(1.1, 1.6, c > 0.0);
}
