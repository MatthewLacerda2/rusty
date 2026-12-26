#define_import_path surface_cache::look

// The rays that find the walls about a patch (`walls.wgsl`).

#import rt::trace::{hit_found, trace_closest}
#import surface_cache::cache::cache
#import surface_cache::patch::{looks, Patch, pause, untraced}
#import surface_cache::rings::{cell_size, ring_of}
#import surface_cache::walls::{along, WAYS, WAYS_REACH, with_wall}

// How steeply the look for walls rises off the surface, over its bumps.
const RISE: f32 = 0.1;

// The nearness of the first thing along way `k`. A thing is hit from its outside alone, so what
// stands over the patch itself is met looking back.
fn wall(p: Patch, origin: vec3<f32>, k: u32) -> f32 {
    let size = cell_size(ring_of(p.side));
    let way = along(p.side, k, p.normal);
    let long = length(way) * size;
    let d = normalize(way * size / long + p.normal * RISE);
    let hit = trace_closest(origin, d, WAYS_REACH * long);
    let end = select(WAYS_REACH * long, hit.t * 0.999, hit_found(hit));
    let back = trace_closest(origin + d * end, -d, end);
    if (hit_found(back)) {
        return long / max(end - back.t, 1e-4);
    }
    return select(0.0, long / hit.t, hit_found(hit));
}

// The walls about it as it now finds them: all of them at its first look.
fn walls_about(p: Patch, origin: vec3<f32>) -> vec4<u32> {
    let first = untraced(p);
    var walls = select(p.walls, vec4<u32>(0u), first);
    let step = cache.frame / pause(p);
    for (var k = 0u; k < looks(p); k++) {
        let which = (step + k) % WAYS;
        walls = with_wall(walls, which, wall(p, origin, which));
    }
    return walls;
}
