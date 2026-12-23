#define_import_path rt::bake_pane

// What a lightmap bake's ray keeps past the panes it crosses (`lighting::lightmap::rays::across`):
// exactly 0 where something stops it, exactly 1 where nothing tints it.

#import rt::bake::{bake_header, bake_tris, bake_runs, bake_colour, bake_corner_color, bake_walk, BakeTri, BAKE_BLOCKS, BAKE_DIMS, BAKE_FILTERS, BAKE_LAMPLESS, BAKE_NONE, BAKE_RUN, BAKE_SEEN, RUN_MULTIPLIES}

// `across::PANE_GAP`.
const PANE_GAP: f32 = 1e-3;
// `across::PANE_STEP`.
const PANE_STEP: vec2<f32> = vec2<f32>(1e-5, 1e-6);

// `Rays::crossing`.
fn pane_crossing(at: u32, bary: vec2<f32>) -> vec3<f32> {
    let run = bake_runs[bake_tris[at].word & BAKE_RUN];
    let color = bake_corner_color(at, 0u) * (1.0 - bary.x - bary.y) + bake_corner_color(at, 1u) * bary.x
        + bake_corner_color(at, 2u) * bary.y;
    let opacity = run.opacity * color.a;
    let through = select(1.0 - opacity, 1.0, (run.flags & RUN_MULTIPLIES) != 0u);
    return mix(vec3<f32>(1.0), bake_colour(at, bary, color.rgb), opacity) * through;
}

fn pane_corner(tri: BakeTri, k: u32) -> vec3<f32> {
    return select(select(tri.c, tri.b, k == 1u), tri.a, k == 0u);
}

// `Rays::one_surface`.
fn pane_one_surface(at: u32, other: u32, dir: vec3<f32>) -> bool {
    let a = bake_tris[at];
    let b = bake_tris[other];
    let na = cross(a.b - a.a, a.c - a.a);
    let nb = cross(b.b - b.a, b.c - b.a);
    let along = dot(na, nb);
    let flat_together = along * along > 0.9999 * dot(na, na) * dot(nb, nb);
    if !flat_together && dot(na, dir) * dot(nb, dir) <= 0.0 {
        return false;
    }
    for (var k = 0u; k < 9u; k++) {
        let c = pane_corner(a, k / 3u);
        let size = abs(c);
        let off = abs(c - pane_corner(b, k % 3u));
        let apart = max(PANE_STEP.x, max(max(size.x, size.y), size.z) * PANE_STEP.y);
        if max(max(off.x, off.y), off.z) <= apart {
            return true;
        }
    }
    return false;
}

// 0 where a triangle of `stops` (0: none asked for) is in the way, else the product over every
// pane of `tints` crossed, nearest first (`Rays::tint`); neither counts `lamp`'s own. One call
// to `bake_walk`, whichever it asks: a driver inlines each.
fn pane_past(origin: vec3<f32>, dir: vec3<f32>, t_min: f32, t_max: f32, stops: u32, tints: u32, lamp: u32) -> vec3<f32> {
    var share = vec3<f32>(1.0);
    var lo = t_min;
    var last = BAKE_NONE;
    var last_t = 0.0;
    var stopping = stops != 0u;
    while stopping || (bake_header.panes != 0u && any(share != vec3<f32>(0.0))) {
        let hit = bake_walk(origin, dir, lo, t_max, select(tints, stops, stopping), stopping, lamp);
        let met = hit.at != BAKE_NONE;
        if stopping {
            if met {
                return vec3<f32>(0.0);
            }
            stopping = false;
            continue;
        }
        if !met {
            break;
        }
        lo = hit.t + max(PANE_STEP.x, hit.t * PANE_STEP.y);
        let near = last != BAKE_NONE && hit.t - last_t <= max(PANE_GAP, hit.t * PANE_GAP);
        if near && pane_one_surface(last, hit.at, dir) {
            continue;
        }
        share *= pane_crossing(hit.at, hit.bary);
        last = hit.at;
        last_t = hit.t;
    }
    return share;
}

// `Rays::reaching`.
fn pane_reaching(lamp: u32, o: vec3<f32>, d: vec3<f32>, t_min: f32, t_max: f32) -> vec3<f32> {
    return pane_past(o, d, t_min, t_max, BAKE_BLOCKS, BAKE_DIMS, lamp);
}

// `Rays::filtered`.
fn pane_filtered(o: vec3<f32>, d: vec3<f32>, t_min: f32, t_max: f32) -> vec3<f32> {
    return pane_past(o, d, t_min, t_max, 0u, BAKE_FILTERS, BAKE_LAMPLESS);
}

// `Rays::seen_past`.
fn pane_seen_past(o: vec3<f32>, d: vec3<f32>, t_min: f32, t_max: f32) -> vec3<f32> {
    return pane_past(o, d, t_min, t_max, BAKE_SEEN, BAKE_FILTERS, BAKE_LAMPLESS);
}
