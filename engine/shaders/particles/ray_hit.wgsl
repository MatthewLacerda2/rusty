// Where a step meets the scene's static geometry: one ray along it through the ray tree
// (`render::rays`), seen or not.
#define_import_path particles::ray_hit

#import rt::trace::{trace_closest, hit_found, hit_normal}
#import particles::collide

// The ray starts this far behind the step, so a particle born on a surface still finds it.
const SKIN: f32 = 0.001;
// A bounce leaves the particle this far off the surface, along its normal. Further than
// `SKIN`, so no later ray from there meets the surface it is leaving, whatever its faces.
const OFF: f32 = 0.002;
// A shorter step traces nothing: the particle is at rest.
const REST: f32 = 1e-5;
// Rounding at the start, and how far past a surface being left the second ray starts.
const PAST: f32 = 2e-5;

// A hit when the step from `start` to `end` (world space) meets a surface.
fn ray_hit(start: vec3<f32>, end: vec3<f32>) -> particles::collide::Hit {
    let miss = particles::collide::Hit(false, vec3<f32>(0.0), vec3<f32>(0.0));
    let step = end - start;
    let len = length(step);
    if (!(len >= REST)) {
        return miss;
    }
    let dir = step / len;
    let origin = start - dir * SKIN;
    var found = trace_closest(origin, dir, len + SKIN);
    var skipped = 0.0;
    // Behind the start and facing away (a zero direction gives the winding's normal turned
    // about): a particle born on a two-sided surface and leaving it. What lies further
    // along the step is still looked for.
    if (hit_found(found) && found.t <= SKIN + PAST && dot(-hit_normal(found, vec3<f32>(0.0)), dir) >= 0.0) {
        skipped = found.t + PAST;
        found = trace_closest(origin + dir * skipped, dir, len + SKIN - skipped);
    }
    if (!hit_found(found)) {
        return miss;
    }
    let normal = hit_normal(found, dir);
    let at = clamp((skipped + found.t - SKIN) / len, 0.0, 1.0);
    return particles::collide::Hit(true, start + step * at + normal * OFF, normal);
}
