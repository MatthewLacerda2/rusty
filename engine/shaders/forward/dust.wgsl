// The births of a `Dissolve` emitter: a pixel the `dissolve` block cut since the last frame
// writes one particle, straight into the emitter's buffer (`passes::particles::gpu::dust`).
// Its entry (`shadergen::assemble::dust`) forces the early depth test: a storage write would
// otherwise happen behind a wall too.

#define_import_path forward::dust

#import forward::bindings::camera
#import particles::gpu::{GpuParticle, packed_axis}

// Mirrors `dust::DustUniform` byte for byte.
struct Dust {
    // World to the emitter's stored space.
    unframe: mat4x4<f32>,
    // What `amount` was last frame; 1 where the surface's alpha is the flake's; density; the
    // view's height in pixels.
    band: vec4<f32>,
    // Lifetime, then speed: min, max.
    life_speed: vec4<f32>,
    // Size, then rotation (radians): min, max.
    size_turn: vec4<f32>,
    color_min: vec4<f32>,
    color_max: vec4<f32>,
    // xyz: the origin shift the stored particles have yet to take; w: spread.
    shift: vec4<f32>,
    // Slots in the ring, the first step to take, a seed, flipbook frames to start from.
    info: vec4<u32>,
};

// Beside the scene group's own bindings (`bind_layouts::shadow_entries`).
@group(2) @binding(9) var<uniform> dust: Dust;
@group(2) @binding(10) var<storage, read_write> flakes: array<GpuParticle>;
@group(2) @binding(11) var<storage, read_write> next_flake: atomic<u32>;

// The mask values cut since the last frame, widened by `slack`.
fn in_band(mask: f32, amount: f32, slack: f32) -> bool {
    return mask >= dust.band.x - slack && mask < amount + slack;
}

fn scrambled(v: u32) -> u32 {
    let state = v * 747796405u + 2891336453u;
    let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
    return (word >> 22u) ^ word;
}

// In [0, 1).
fn random(state: ptr<function, u32>) -> f32 {
    *state = scrambled(*state);
    return f32(*state >> 8u) / 16777216.0;
}

// How wide a pixel is in the world at `world`: the vertical scale of `view_proj`'s y row.
fn pixel_size(world: vec3<f32>) -> f32 {
    let vp = camera.view_proj;
    let w = (vp * vec4<f32>(world, 1.0)).w;
    let up = length(vec3<f32>(vp[0].y, vp[1].y, vp[2].y));
    return 2.0 * abs(w) / max(up * dust.band.w, 1e-6);
}

// `normal` is a unit, on the side seen; `color` the lit surface's, not multiplied by its alpha
// and before the fog: the flake takes both as it is drawn.
fn spawn(world: vec3<f32>, normal: vec3<f32>, color: vec4<f32>, pixel: vec2<f32>) {
    let cell = vec2<u32>(pixel);
    var state = scrambled(cell.x + scrambled(cell.y + scrambled(dust.info.z)));
    // First, so a density keeps the same pixels whatever the emitter draws after.
    if (random(&state) >= dust.band.z) {
        return;
    }
    let jitter = vec3<f32>(random(&state), random(&state), random(&state)) * 2.0 - 1.0;
    let launch = normal + jitter * dust.shift.w;
    let far = length(launch);
    let speed = mix(dust.life_speed.z, dust.life_speed.w, random(&state));
    let velocity = select(vec3<f32>(0.0), launch / far * speed, far > 1e-5);
    let tint = mix(dust.color_min, dust.color_max, random(&state));

    var p: GpuParticle;
    p.position = (dust.unframe * vec4<f32>(world, 1.0)).xyz - dust.shift.xyz;
    p.velocity = (dust.unframe * vec4<f32>(velocity, 0.0)).xyz;
    p.lifetime = mix(dust.life_speed.x, dust.life_speed.y, random(&state));
    p.age = 0.0;
    p.color = vec4<f32>(color.rgb, mix(1.0, color.a, dust.band.y)) * tint;
    p.size = mix(dust.size_turn.x, dust.size_turn.y, random(&state)) * pixel_size(world);
    p.rotation = mix(dust.size_turn.z, dust.size_turn.w, random(&state));
    p.start_frame = min(u32(random(&state) * f32(dust.info.w)), dust.info.w - 1u);
    p.next = dust.info.y;
    let z = random(&state) * 2.0 - 1.0;
    let around = random(&state) * 6.2831853;
    p.tumble = packed_axis(vec3<f32>(sqrt(1.0 - z * z) * vec2<f32>(cos(around), sin(around)), z));
    p.spin = 1.0;
    flakes[atomicAdd(&next_flake, 1u) % dust.info.x] = p;
}
