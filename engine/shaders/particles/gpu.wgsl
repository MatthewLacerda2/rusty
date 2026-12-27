// Shared by a GPU emitter's step and draw; Rust twins, field for field:
// `passes::particles::gpu::record`.
#define_import_path particles::gpu

#import particles::forces::GpuForces

// A slot's `next` when nothing lives in it: zero, so an all-zero buffer is empty.
const EMPTY: u32 = 0u;
// Samples per over-life curve.
const LUT_SIZE: u32 = 64u;

struct GpuParticle {
    position: vec3<f32>,
    lifetime: f32,
    velocity: vec3<f32>,
    age: f32,
    color: vec4<f32>,
    size: f32,
    rotation: f32,
    start_frame: u32,
    // The first step it has yet to take (steps count from 1), or EMPTY.
    next: u32,
    // A mesh's `packed_axis`.
    tumble: u32,
    spin: f32,
};

// What a birth upload carries: the particle, its slot, and the time its steps
// older than the uploaded window took (0 when it has none).
struct GpuBirth {
    particle: GpuParticle,
    slot: u32,
    // Pads to 16 bytes; a vec2 would make the record 112.
    @size(12) jumped: f32,
};

struct GpuEmitter {
    // Where the stored positions are drawn: the emitter's `gpu_space` when `Local`, else identity.
    frame: mat4x4<f32>,
    // xyz: gravity in the stored space; w: the time the steps older than the
    // window took for a particle stepped at the last upload.
    gravity: vec4<f32>,
    light: vec4<f32>,
    // Flipbook columns, rows, cycles; soft-fade distance.
    sheet: vec4<f32>,
    // Stretch length scale, speed scale; TAA reactivity; 1 where it draws meshes.
    stretch: vec4<f32>,
    // Render mode code; slots in use; the step to move to; the step of `dts[0]`.
    info: vec4<u32>,
    // Births to scatter this upload; `dts` in use.
    counts: vec4<u32>,
    // Floating-origin shift.
    shift: vec4<f32>,
    forces: GpuForces,
    // Response (0 none, 1 die, 2 bounce), bounciness, thickness, unused.
    hit: vec4<f32>,
    unframe: mat4x4<f32>,
};

// The ray tree takes group 3.
#ifdef STATIC_RAYS
@group(0) @binding(1) var<uniform> gpu_emitter: GpuEmitter;
@group(0) @binding(3) var<storage, read> gpu_lut: array<vec4<f32>>;
#else
@group(3) @binding(1) var<uniform> gpu_emitter: GpuEmitter;
@group(3) @binding(3) var<storage, read> gpu_lut: array<vec4<f32>>;
#endif

fn packed_axis(v: vec3<f32>) -> u32 {
    let n = v / (abs(v.x) + abs(v.y) + abs(v.z));
    let folded = (vec2<f32>(1.0) - abs(n.yx)) * select(vec2<f32>(-1.0), vec2<f32>(1.0), n.xy >= vec2<f32>(0.0));
    return pack2x16snorm(select(n.xy, folded, n.z < 0.0));
}

fn axis_of(tumble: u32) -> vec3<f32> {
    let e = unpack2x16snorm(tumble);
    let z = 1.0 - abs(e.x) - abs(e.y);
    let under = max(-z, 0.0);
    let v = vec3<f32>(e - select(vec2<f32>(-under), vec2<f32>(under), e >= vec2<f32>(0.0)), z);
    return normalize(v);
}

// As `Particle::life_t`.
fn life_t(p: GpuParticle) -> f32 {
    return life_at(p.age, p.lifetime);
}

fn life_at(age: f32, lifetime: f32) -> f32 {
    if (lifetime <= 0.0) {
        return 1.0;
    }
    return clamp(age / lifetime, 0.0, 1.0);
}

fn sample_at(t: f32) -> vec2<f32> {
    let x = clamp(t, 0.0, 1.0) * f32(LUT_SIZE - 1u);
    let i = min(floor(x), f32(LUT_SIZE - 2u));
    return vec2<f32>(i, x - i);
}

// The table at `t`, curve row `row` (0: size/drag/spin/force, 1: colour), linear.
fn lut_at(row: u32, t: f32) -> vec4<f32> {
    let at = sample_at(t);
    let i = row * LUT_SIZE + u32(at.x);
    return mix(gpu_lut[i], gpu_lut[i + 1u], at.y);
}
