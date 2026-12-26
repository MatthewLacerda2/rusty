// Where a step meets the scene's static geometry: one ray along it through the ray tree
// (`render::rays`), seen or not.
#define_import_path particles::ray_hit

#import rt::trace::{trace_closest, hit_found, hit_normal}
#import particles::collide

// The ray starts this far behind the step, so a particle resting on a surface still finds it.
const SKIN: f32 = 0.02;
// A shorter step traces nothing: the particle is at rest.
const REST: f32 = 1e-5;
// How far behind the start a surface faced from its back still counts as met.
const BEHIND: f32 = 0.001;

// A hit when the step from `start` to `end` (world space) meets a surface.
fn ray_hit(start: vec3<f32>, end: vec3<f32>) -> particles::collide::Hit {
    let miss = particles::collide::Hit(false, 0.0, vec3<f32>(0.0));
    let step = end - start;
    let len = length(step);
    if (!(len >= REST)) {
        return miss;
    }
    let dir = step / len;
    let found = trace_closest(start - dir * SKIN, dir, len + SKIN);
    if (!hit_found(found)) {
        return miss;
    }
    // Behind the start and facing away: a particle leaving a two-sided surface, not one
    // meeting it. A zero direction gives the winding's normal turned about.
    if (found.t < SKIN - BEHIND && dot(-hit_normal(found, vec3<f32>(0.0)), dir) >= 0.0) {
        return miss;
    }
    let at = clamp((found.t - SKIN) / len, 0.0, 1.0);
    return particles::collide::Hit(true, at, hit_normal(found, dir));
}
