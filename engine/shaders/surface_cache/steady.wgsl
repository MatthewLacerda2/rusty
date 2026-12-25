// The normal of the surface a pixel lies on, rebuilt from the depth.

#define_import_path surface_cache::steady

#import lighting::screen_space::{flatter, load_depth, world_px}
#import surface_cache::cache::{t_depth, view}

// How far depth `d` at `px` is from the line its two neighbours along `way` draw to it: none on
// one plane, whose depth is linear across the screen.
fn off_line(px: vec2<i32>, d: f32, way: vec2<i32>) -> f32 {
    return abs(2.0 * load_depth(t_depth, px + way) - load_depth(t_depth, px + 2 * way) - d);
}

// The step along `way` to a neighbour on this pixel's surface. The smaller step alone is the
// other surface's on a pixel barely past a corner, so a side clearly on the pixel's plane goes
// first.
fn along(px: vec2<i32>, P: vec3<f32>, d: f32, way: vec2<i32>) -> vec3<f32> {
    let v = view();
    let back = P - world_px(t_depth, v, px - way);
    let fwd = world_px(t_depth, v, px + way) - P;
    let off = vec2<f32>(off_line(px, d, -way), off_line(px, d, way));
    if (2.0 * off.x < off.y) {
        return back;
    }
    if (2.0 * off.y < off.x) {
        return fwd;
    }
    return flatter(back, fwd, v.forward);
}

// `lighting::screen_space::normal_at`, true up to a corner. `P`: the pixel's point.
fn surface_normal(px: vec2<i32>, P: vec3<f32>) -> vec3<f32> {
    let d = load_depth(t_depth, px);
    let c = cross(along(px, P, d, vec2<i32>(1, 0)), along(px, P, d, vec2<i32>(0, 1)));
    if (dot(c, c) < 1e-20) {
        return vec3<f32>(0.0);
    }
    let N = normalize(c);
    return select(N, -N, dot(N, view().eye - P) < 0.0);
}

// Pixels to the neighbours a surface must share its plane with.
const STEADY: i32 = 2;

// Zero at a crease, whose depth steps cross two surfaces and give the normal of neither: a plane
// holds five neighbours of eight, even along its edge.
fn steady_normal(px: vec2<i32>) -> vec3<f32> {
    let v = view();
    let last = vec2<i32>(textureDimensions(t_depth)) - 1;
    let at = clamp(px, min(vec2<i32>(STEADY), last / 2), max(last - STEADY, last / 2));
    let world = world_px(t_depth, v, at);
    let n = surface_normal(at, world);
    var held = 0u;
    for (var i = 0; i < 9; i++) {
        let to = world_px(t_depth, v, at + (vec2<i32>(i % 3, i / 3) - 1) * STEADY) - world;
        held += u32(i != 4 && abs(dot(to, n)) <= 0.2 * length(to));
    }
    return select(vec3<f32>(0.0), n, held >= 5u);
}
