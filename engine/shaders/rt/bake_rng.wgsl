#define_import_path rt::bake_rng

// `lighting::lightmap::rng::Rng`'s twin: SplitMix64 seeded per texel from (seed, mesh, texel),
// in 32-bit halves (WGSL has no u64). A draw is bit-equal to the CPU's
// (`rays::bake::tracer::rng_gpu_tests`). A u64 is `vec2<u32>(low, high)`.

const BAKE_GOLDEN: vec2<u32> = vec2<u32>(0x7f4a7c15u, 0x9e3779b9u);

fn bake_add64(a: vec2<u32>, b: vec2<u32>) -> vec2<u32> {
    let lo = a.x + b.x;
    return vec2<u32>(lo, a.y + b.y + select(0u, 1u, lo < a.x));
}

// The full 64-bit product of two u32s.
fn bake_wide(a: u32, b: u32) -> vec2<u32> {
    let a0 = a & 0xffffu;
    let a1 = a >> 16u;
    let b0 = b & 0xffffu;
    let b1 = b >> 16u;
    let low = a0 * b0;
    let mid_a = a1 * b0;
    let mid_b = a0 * b1;
    let mid = (low >> 16u) + (mid_a & 0xffffu) + (mid_b & 0xffffu);
    let lo = (low & 0xffffu) | (mid << 16u);
    let hi = a1 * b1 + (mid_a >> 16u) + (mid_b >> 16u) + (mid >> 16u);
    return vec2<u32>(lo, hi);
}

// The low 64 bits of `a * b`, as Rust's `wrapping_mul`.
fn bake_mul64(a: vec2<u32>, b: vec2<u32>) -> vec2<u32> {
    let low = bake_wide(a.x, b.x);
    return vec2<u32>(low.x, low.y + a.x * b.y + a.y * b.x);
}

// `a >> n` for `n` in 1..32.
fn bake_shr64(a: vec2<u32>, n: u32) -> vec2<u32> {
    return vec2<u32>((a.x >> n) | (a.y << (32u - n)), a.y >> n);
}

fn bake_mix(z0: vec2<u32>) -> vec2<u32> {
    var z = bake_mul64(z0 ^ bake_shr64(z0, 30u), vec2<u32>(0x1ce4e5b9u, 0xbf58476du));
    z = bake_mul64(z ^ bake_shr64(z, 27u), vec2<u32>(0x133111ebu, 0x94d049bbu));
    return z ^ bake_shr64(z, 31u);
}

// `Rng::new(seed, mesh, texel)` for a mesh and texel below 2^32.
fn bake_rng(seed: vec2<u32>, mesh: u32, texel: u32) -> vec2<u32> {
    var s = seed ^ BAKE_GOLDEN;
    s ^= bake_mix(bake_mul64(vec2<u32>(mesh, 0u), vec2<u32>(0xed558ccdu, 0xff51afd7u)));
    s ^= bake_mix(bake_mul64(vec2<u32>(texel, 0u), vec2<u32>(0x1a85ec53u, 0xc4ceb9feu)));
    return s;
}

// `Rng::next_f32`: 24 bits of the mixed state, in [0, 1).
fn bake_next(state: ptr<function, vec2<u32>>) -> f32 {
    *state = bake_add64(*state, BAKE_GOLDEN);
    return f32(bake_mix(*state).y >> 8u) / 16777216.0;
}

// The texel's stream for a shader drawing on through several modules: `bake_seed` it once
// per texel, then `bake_draw` as the CPU calls `next_f32`.
var<private> bake_state: vec2<u32>;

fn bake_seed(seed: vec2<u32>, mesh: u32, texel: u32) {
    bake_state = bake_rng(seed, mesh, texel);
}

fn bake_draw() -> f32 {
    var state = bake_state;
    let x = bake_next(&state);
    bake_state = state;
    return x;
}

// Two draws, x first: `own::jitter`.
fn bake_jitter() -> vec2<f32> {
    let x = bake_draw();
    return vec2<f32>(x, bake_draw());
}

// `check::below`: a cell of `n`, from one draw.
fn bake_below(n: u32) -> u32 {
    return min(u32(bake_draw() * f32(n)), n - 1u);
}

// The stream where a texel left it: a progressive bake keeps it between passes.
fn bake_resume(state: vec2<u32>) {
    bake_state = state;
}

fn bake_kept() -> vec2<u32> {
    return bake_state;
}

// `trace::cosine_sample`, two draws: `glam::Vec3::any_orthonormal_pair`'s first, second in
// `s`; `signum` keeps -0's sign.
fn bake_cosine(n: vec3<f32>) -> vec3<f32> {
    let u1 = bake_draw();
    let u2 = bake_draw();
    let r = sqrt(u1);
    let phi = 6.28318530717959 * u2;
    let local = vec3<f32>(r * cos(phi), r * sin(phi), sqrt(max(1.0 - u1, 0.0)));
    let sign = select(1.0, -1.0, (bitcast<u32>(n.z) & 0x80000000u) != 0u);
    let a = -1.0 / (sign + n.z);
    let b = n.x * n.y * a;
    let t = vec3<f32>(1.0 + sign * n.x * n.x * a, sign * b, -sign * n.x);
    let s = vec3<f32>(b, sign + n.y * n.y * a, -n.y);
    return normalize(t * local.x + s * local.y + n * local.z);
}
