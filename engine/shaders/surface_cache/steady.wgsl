// The normal of the surface a pixel lies on, rebuilt from the depth.

#define_import_path surface_cache::steady

#import lighting::screen_space::{normal_at, world_px}
#import surface_cache::cache::{t_depth, view}

// Pixels to the neighbours a surface must share its plane with.
const STEADY: i32 = 2;

// Zero at a crease, whose depth steps cross two surfaces and give the normal of neither: a plane
// holds five neighbours of eight, even along its edge.
fn steady_normal(px: vec2<i32>) -> vec3<f32> {
    let v = view();
    let last = vec2<i32>(textureDimensions(t_depth)) - 1;
    let at = clamp(px, min(vec2<i32>(STEADY), last / 2), max(last - STEADY, last / 2));
    let world = world_px(t_depth, v, at);
    let n = normal_at(t_depth, v, at, world, 1);
    var held = 0u;
    for (var i = 0; i < 9; i++) {
        let to = world_px(t_depth, v, at + (vec2<i32>(i % 3, i / 3) - 1) * STEADY) - world;
        held += u32(i != 4 && abs(dot(to, n)) <= 0.2 * length(to));
    }
    return select(vec3<f32>(0.0), n, held >= 5u);
}
