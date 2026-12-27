// Where a step meets what the screen's base camera saw last frame: its opaque depth, kept
// with that frame's matrices (`render::passes::particles::gpu::depth`). With none, the
// matrices are zero, which puts every point off screen.
#define_import_path particles::depth_hit

#import depth::is_sky
#import lighting::screen_space::{View, screen_uv, load_depth, world_at, normal_at}
#import particles::collide::Hit

@group(0) @binding(0) var<uniform> seen: View;
@group(0) @binding(1) var seen_depth: texture_depth_2d;

// A step may start this far behind the surface and still hit: rounding leaves a particle
// at rest there.
const SKIN: f32 = 0.02;
// A step that bounces stops this share of the way to the surface, never inside it.
const SHORT_OF: f32 = 0.99;

// A hit when the step from `start` to `end` (world space) crosses the surface seen at `end`
// and ends within `thickness` behind it.
fn depth_hit(start: vec3<f32>, end: vec3<f32>, thickness: f32) -> Hit {
    let miss = Hit(false, vec3<f32>(0.0), vec3<f32>(0.0));
    let uv = screen_uv(seen, end);
    if (uv.x < 0.0) {
        return miss;
    }
    let px = vec2<i32>(uv * vec2<f32>(textureDimensions(seen_depth)));
    let d = load_depth(seen_depth, px);
    if (is_sky(d)) {
        return miss;
    }
    let surface = world_at(seen_depth, seen, px, d);
    let n = normal_at(seen_depth, seen, px, surface, 1);
    if (all(n == vec3<f32>(0.0))) {
        return miss;
    }
    let ends_at = dot(end - surface, n);
    let starts_at = dot(start - surface, n);
    if (!(ends_at < 0.0 && ends_at >= -thickness && starts_at >= -SKIN)) {
        return miss;
    }
    let at = clamp(starts_at / (starts_at - ends_at), 0.0, 1.0);
    return Hit(true, start + (end - start) * (at * SHORT_OF), n);
}
