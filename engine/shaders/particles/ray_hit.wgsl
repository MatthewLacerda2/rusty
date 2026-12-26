// Where a step meets the scene's static geometry: one ray along it through the ray tree
// (`render::rays`), seen or not.
#define_import_path particles::ray_hit

#import rt::trace::{trace_closest, hit_found, hit_normal}
#import particles::collide

// The ray starts this far behind the step, so a particle born on a surface still finds it.
const SKIN: f32 = 0.001;
// No step ends closer to a surface than this. Further than `SKIN`, so no later ray from a
// bounce meets the surface it is leaving, whatever its faces.
const OFF: f32 = 0.002;
// The ray's reach past the step: `OFF` square off a surface is `OFF / cos` along the ray,
// so slopes to about 86 degrees.
const REACH: f32 = 0.032;
// A shorter step traces nothing: the particle is at rest.
const REST: f32 = 1e-5;
// Rounding (at the start, about `OFF`), and how far past a surface left the second ray starts.
const PAST: f32 = 2e-5;

// A hit when the step from `start` to `end` (world space) ends within `OFF` of a surface or
// past it. The stop is back along the step: pushing along the normal creeps down slopes.
fn ray_hit(start: vec3<f32>, end: vec3<f32>) -> particles::collide::Hit {
    let miss = particles::collide::Hit(false, vec3<f32>(0.0), vec3<f32>(0.0));
    let step = end - start;
    let len = length(step);
    if (!(len >= REST)) {
        return miss;
    }
    let dir = step / len;
    let origin = start - dir * SKIN;
    var found = trace_closest(origin, dir, len + SKIN + REACH);
    var skipped = 0.0;
    // Behind the start and facing away (a zero direction gives the winding's normal turned
    // about): born on a two-sided surface and leaving it. Look further along the step.
    if (hit_found(found) && found.t <= SKIN + PAST && dot(-hit_normal(found, vec3<f32>(0.0)), dir) >= 0.0) {
        skipped = found.t + PAST;
        found = trace_closest(origin + dir * skipped, dir, len + SKIN + REACH - skipped);
    }
    if (!hit_found(found)) {
        return miss;
    }
    let normal = hit_normal(found, dir);
    // The surface's distance from `start`, along the step and square off it.
    let to = skipped + found.t - SKIN;
    let facing = max(-dot(dir, normal), 1e-6);
    let off = to * facing;
    if ((to - len) * facing >= OFF - PAST) {
        return miss;
    }
    var stop = start + dir * max(to - OFF / facing, 0.0);
    // Born nearer than `OFF`: out to it.
    if (off < OFF - PAST) {
        stop = start + normal * (OFF - off);
    }
    return particles::collide::Hit(true, stop, normal);
}
