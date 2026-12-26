// What a `Gpu` particle does where its step meets a surface (`collision` and `bounciness`, as
// `app::systems::particles::resolve_collision` does them on `Cpu`), apart from where the `Hit`
// comes from: `particles::depth_hit` finds one in the camera's depth, `particles::ray_hit`
// in the static geometry.
#define_import_path particles::collide

#import particles::gpu::{GpuParticle, gpu_emitter}

// `gpu_emitter.hit.x`: the response.
const DIE: f32 = 1.0;
// A step that bounces stops this share of the way to the surface, never inside it.
const SHORT_OF: f32 = 0.99;

struct Hit {
    found: bool,
    // The share of the step, from its start, that reaches the surface.
    at: f32,
    // Unit, in world space, out of the surface.
    normal: vec3<f32>,
};

// `start` and `end` are the step's ends in world space; `p` is at `end`, in the stored space.
fn respond(p: ptr<function, GpuParticle>, h: Hit, start: vec3<f32>, end: vec3<f32>) {
    if (gpu_emitter.hit.x == DIE) {
        // It stops drawing; the sim counts it until its lifetime ends.
        (*p).age = (*p).lifetime;
        return;
    }
    let frame = gpu_emitter.frame;
    let velocity = (frame * vec4<f32>((*p).velocity, 0.0)).xyz;
    let into = dot(velocity, h.normal);
    // Leaving already: a reflection would send it back in.
    if (into >= 0.0) {
        return;
    }
    let bounced = (velocity - 2.0 * into * h.normal) * gpu_emitter.hit.y;
    let at = start + (end - start) * (h.at * SHORT_OF);
    (*p).velocity = (gpu_emitter.unframe * vec4<f32>(bounced, 0.0)).xyz;
    (*p).position = (gpu_emitter.unframe * vec4<f32>(at, 1.0)).xyz;
}
