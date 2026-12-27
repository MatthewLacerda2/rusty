// Where a `Gpu` emitter's particle draws its mesh: `mesh_particle_matrix` of the `Cpu` ones, from
// the particle's own record (`particles::gpu::GpuParticle`), which `instances` is bound to.

#define_import_path forward::particle_mesh

#import particles::gpu::{axis_of, life_at, sample_at}

// A `GpuParticle` in `InstanceData`s.
const WORDS: u32 = 5u;

fn curve_at(age: f32, lifetime: f32) -> vec2<f32> {
    return sample_at(life_at(age, lifetime));
}

fn turned(q: vec4<f32>, v: vec3<f32>) -> vec3<f32> {
    return v + 2.0 * cross(q.xyz, cross(q.xyz, v) + q.w * v);
}

// Its own tumble first, then its emitter's `turn`, as `Particle::orientation`.
fn placement(at: vec3<f32>, size: f32, angle: f32, tumble: u32, turn: vec4<f32>) -> mat4x4<f32> {
    let half_angle = angle * 0.5;
    let q = vec4<f32>(axis_of(tumble) * sin(half_angle), cos(half_angle));
    return mat4x4<f32>(
        vec4<f32>(turned(turn, turned(q, vec3<f32>(size, 0.0, 0.0))), 0.0),
        vec4<f32>(turned(turn, turned(q, vec3<f32>(0.0, size, 0.0))), 0.0),
        vec4<f32>(turned(turn, turned(q, vec3<f32>(0.0, 0.0, size))), 0.0),
        vec4<f32>(at, 1.0),
    );
}
