#define_import_path surface_cache::tint

// A colour in a word: nine bits a channel over a shared exponent.

fn pack_tint(c: vec3<f32>) -> u32 {
    let held = clamp(c, vec3<f32>(0.0), vec3<f32>(60000.0));
    let most = max(max(held.r, held.g), held.b);
    let e = clamp(i32(floor(log2(max(most, 1e-9)))) + 1, -15, 16);
    let q = min(vec3<u32>(held * exp2(f32(9 - e)) + 0.5), vec3<u32>(511u));
    return q.r | (q.g << 9u) | (q.b << 18u) | (u32(e + 15) << 27u);
}

fn unpack_tint(w: u32) -> vec3<f32> {
    let q = vec3<u32>(w, w >> 9u, w >> 18u) & vec3<u32>(511u);
    return vec3<f32>(q) * exp2(f32(w >> 27u) - 24.0);
}

fn sum_of(c: vec3<f32>) -> f32 {
    return c.r + c.g + c.b;
}
