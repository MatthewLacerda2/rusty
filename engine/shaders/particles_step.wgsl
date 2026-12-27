// A GPU emitter's update. Each step in the uploaded window takes its own `dt`, so on one adapter a
// run draws the same particles whatever the frame rate, save a moving `World` emitter's placed
// forces; older steps are one closed-form `jump`. A step is
// `app::systems::particles::integrate_and_collide`, colliding with what the camera saw (or,
// under `STATIC_RAYS`, with the static geometry's ray tree), not the physics world (`jump`
// leaves forces and collision out). Its CPU twin, which changes
// with it and leaves collision out, is `render::passes::particles::gpu::twin`.
#import particles::gpu::{GpuParticle, GpuBirth, EMPTY, gpu_emitter, life_t, lut_at}
#import particles::forces::force_at
#import particles::collide::respond
#ifdef STATIC_RAYS
#import particles::ray_hit::ray_hit
#else
#import particles::depth_hit::depth_hit
#endif

#ifdef STATIC_RAYS
@group(0) @binding(2) var<storage, read_write> particles: array<GpuParticle>;
@group(0) @binding(4) var<storage, read> dts: array<vec2<f32>>;
#else
@group(3) @binding(2) var<storage, read_write> particles: array<GpuParticle>;
@group(3) @binding(4) var<storage, read> dts: array<vec2<f32>>;
@group(3) @binding(5) var<storage, read> births: array<GpuBirth>;
#endif

// Births trace nothing: the plain module holds their one pipeline.
#ifndef STATIC_RAYS
@compute @workgroup_size(64)
fn cs_birth(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= gpu_emitter.counts.x) {
        return;
    }
    let b = births[id.x];
    var p = b.particle;
    let first = gpu_emitter.info.w;
    // A birth older than the window jumps by its own time, so `cs_step`'s jump (the emitter's
    // time) is only ever the particles stepped at the last upload.
    if (p.next != EMPTY && p.next < first) {
        jump(&p, first - p.next, gpu_emitter.gravity.xyz, b.jumped);
        p.next = select(first, EMPTY, is_dead(p));
    }
    particles[b.slot] = p;
}
#endif

// `age < lifetime` failing, a NaN lifetime included, as on the CPU.
fn is_dead(p: GpuParticle) -> bool {
    return !(p.age < p.lifetime);
}

// `n` steps of `span` seconds at once, curves held: the sum of the series
// v <- (v + g dt) k (k the drag factor) at the mean `dt`.
fn jump(p: ptr<function, GpuParticle>, n: u32, g: vec3<f32>, span: f32) {
    let curves = lut_at(0u, life_t(*p));
    let nf = f32(n);
    let dt = span / nf;
    let k = max(1.0 - curves.y * dt, 0.0);
    let v = (*p).velocity;
    if (abs(1.0 - k) < 1e-6) {
        (*p).velocity = v + g * dt * nf;
        (*p).position = (*p).position + (v * nf + g * dt * nf * (nf + 1.0) * 0.5) * dt;
    } else {
        let rest = g * dt * k / (1.0 - k);
        let kn = select(0.0, pow(k, nf), k > 0.0);
        (*p).velocity = (v - rest) * kn + rest;
        (*p).position = (*p).position + ((v - rest) * k * (1.0 - kn) / (1.0 - k) + rest * nf) * dt;
    }
    (*p).rotation = (*p).rotation + radians(curves.z) * span * (*p).spin;
    (*p).age = (*p).age + span;
}

@compute @workgroup_size(64)
fn cs_step(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= gpu_emitter.info.y) {
        return;
    }
    var p = particles[id.x];
    let goal = gpu_emitter.info.z;
    let first = gpu_emitter.info.w;
    let kept = gpu_emitter.counts.y;
    if (p.next == EMPTY) {
        return;
    }
    p.position = p.position + gpu_emitter.shift.xyz;
    if (p.next > goal || kept == 0u) {
        particles[id.x] = p;
        return;
    }
    let g = gpu_emitter.gravity.xyz;
    if (p.next < first) {
        jump(&p, first - p.next, g, gpu_emitter.gravity.w);
        p.next = select(first, EMPTY, is_dead(p));
    }
    // At most `kept` steps: `first + kept - 1` is the goal.
    for (var k = 0u; k < kept && p.next != EMPTY && p.next <= goal; k = k + 1u) {
        // `dt`, and the emitter's running time when the step starts.
        let step = dts[min(p.next - first, kept - 1u)];
        let dt = step.x;
        let curves = lut_at(0u, life_t(p));
        var pushed = g;
        if (gpu_emitter.forces.force.w > 0.0) {
            pushed = pushed + force_at(gpu_emitter.forces, p.position, curves.w, step.y);
        }
        p.velocity = p.velocity + pushed * dt;
        p.velocity = p.velocity * max(1.0 - curves.y * dt, 0.0);
        p.rotation = p.rotation + radians(curves.z) * dt * p.spin;
        let before = p.position;
        p.position = p.position + p.velocity * dt;
        p.age = p.age + dt;
        if (gpu_emitter.hit.x > 0.0) {
            let start = (gpu_emitter.frame * vec4<f32>(before, 1.0)).xyz;
            let end = (gpu_emitter.frame * vec4<f32>(p.position, 1.0)).xyz;
#ifdef STATIC_RAYS
            let hit = ray_hit(start, end);
#else
            let hit = depth_hit(start, end, gpu_emitter.hit.z);
#endif
            if (hit.found) {
                respond(&p, hit);
            }
        }
        p.next = select(p.next + 1u, EMPTY, is_dead(p));
    }
    particles[id.x] = p;
}
