// What a `Gpu` particle does where its step meets a surface (`collision` and `bounciness`, as
// `app::systems::particles::resolve_collision` does them on `Cpu`), apart from where the `Hit`
// comes from: `particles::depth_hit` finds one in the camera's depth, `particles::ray_hit`
// in the static geometry.
#define_import_path particles::collide

#import particles::gpu::{GpuParticle, gpu_emitter}

// `gpu_emitter.hit.x`: the response.
const DIE: f32 = 1.0;
struct Hit {
    found: bool,
    // Where a bounce leaves the particle, in world space: never inside the surface.
    stop: vec3<f32>,
    // Unit, in world space, out of the surface.
    normal: vec3<f32>,
};

// `p` is at the step's end, in the stored space.
fn respond(p: ptr<function, GpuParticle>, h: Hit) {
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
    if (gpu_emitter.stretch.w > 0.0) {
        // A mesh loses spin as it loses speed, so a chip at rest lies still.
        (*p).spin = (*p).spin * clamp(gpu_emitter.hit.y, 0.0, 1.0);
    }
    (*p).velocity = (gpu_emitter.unframe * vec4<f32>(bounced, 0.0)).xyz;
    (*p).position = (gpu_emitter.unframe * vec4<f32>(h.stop, 1.0)).xyz;
}
