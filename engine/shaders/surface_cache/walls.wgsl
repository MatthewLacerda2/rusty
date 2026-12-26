#define_import_path surface_cache::walls

// What stands about a patch, so that no surface behind it takes its light: how near the first
// thing is along eight ways of its plane. Ways and distances are in cells of the two axes its side
// spans.

#import surface_cache::rings::SIDES

// In `Patch::walls`, before its first look.
const UNTRACED: u32 = 0xffffffffu;
// As far as a gather reads a patch from.
const WAYS_REACH: f32 = 1.6;
const WAYS: u32 = 8u;
// One over the nearest told apart, a fiftieth of a cell.
const NEAREST: f32 = 50.0;

// Even: along an axis. Odd: between two.
fn way(k: u32) -> vec2<f32> {
    let at = array<f32, 8>(1.0, 1.0, 0.0, -1.0, -1.0, -1.0, 0.0, 1.0);
    return vec2<f32>(at[k], at[(k + 6u) % 8u]);
}

fn across(side: u32) -> vec2<u32> {
    let axis = (side % SIDES) / 2u;
    return vec2<u32>((axis + 1u) % 3u, (axis + 2u) % 3u);
}

// `way(k)` in the world, along the surface of normal `n`.
fn along(side: u32, k: u32, n: vec3<f32>) -> vec3<f32> {
    let axes = across(side);
    let axis = (side % SIDES) / 2u;
    let e = way(k);
    var d = vec3<f32>(0.0);
    d[axes.x] = e.x;
    d[axes.y] = e.y;
    d[axis] = -(n[axes.x] * e.x + n[axes.y] * e.y) / n[axis];
    return d;
}

// One over the distance of way `k`'s wall, 0 for none.
fn nearness(walls: vec4<u32>, k: u32) -> f32 {
    return unpack2x16unorm(walls[k / 2u])[k % 2u] * NEAREST;
}

fn with_wall(walls: vec4<u32>, k: u32, near: f32) -> vec4<u32> {
    var all = walls;
    var pair = unpack2x16unorm(all[k / 2u]);
    pair[k % 2u] = min(near / NEAREST, 0.999);
    all[k / 2u] = pack2x16unorm(pair);
    return all;
}

// Of the way to a wall: what lies hard by it is on this side, for a corner's own surfaces, and what
// is this far past it is not, for a wall of 0.1 m seen from the far end of the widest cell's reach.
const HARD_BY: f32 = 1.005;
const PAST: f32 = 1.015;

// Whether what is `off` a patch, in cells, is on its side of every wall.
fn passes(walls: vec4<u32>, side: u32, off: vec3<f32>) -> f32 {
    if (walls.x == UNTRACED) {
        return 0.0;
    }
    let axes = across(side);
    let v = vec2<f32>(off[axes.x], off[axes.y]);
    let a = abs(v);
    let along_x = nearness(walls, 4u * u32(v.x < 0.0));
    let along_y = nearness(walls, 2u + 4u * u32(v.y < 0.0));
    let slant = nearness(walls, select(select(5u, 7u, v.x >= 0.0), select(3u, 1u, v.x >= 0.0), v.y >= 0.0));
    // Walls square to the axes, two in a corner: each goes on as far as it may.
    var past = max(a.x * along_x, a.y * along_y);
    if (max(along_x, along_y) == 0.0) {
        // One that ends short of both.
        past = max(a.x, a.y) * slant;
    } else if (slant > 1.005 * max(along_x, along_y)) {
        // One that turns: a straight wall's nearness is linear in the way to it, so this is exact.
        let less = min(a.x, a.y);
        past = (max(a.x, a.y) - less) * select(along_y, along_x, a.x >= a.y) + less * slant;
    }
    return saturate((PAST - past) / (PAST - HARD_BY));
}
