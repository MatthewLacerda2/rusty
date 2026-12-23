#define_import_path rt::bake_pane

// What a lightmap bake's ray keeps past the panes it crosses (`lighting::lightmap::rays::across`):
// exactly 0 where something stops it, exactly 1 where nothing tints it.

#import rt::bake::{bake_header, bake_tris, bake_runs, bake_corner_color, bake_walk, BAKE_BLOCKS, BAKE_DIMS, BAKE_FILTERS, BAKE_LAMPLESS, BAKE_NONE, BAKE_RUN, BAKE_SEEN, RUN_MULTIPLIES}

// `across::PANE_GAP`.
const PANE_GAP: f32 = 1e-3;

// `Rays::crossing`.
fn pane_crossing(at: u32, bary: vec2<f32>) -> vec3<f32> {
    let run = bake_runs[bake_tris[at].word & BAKE_RUN];
    let color = bake_corner_color(at, 0u) * (1.0 - bary.x - bary.y) + bake_corner_color(at, 1u) * bary.x
        + bake_corner_color(at, 2u) * bary.y;
    let opacity = run.opacity * color.a;
    let through = select(1.0 - opacity, 1.0, (run.flags & RUN_MULTIPLIES) != 0u);
    return mix(vec3<f32>(1.0), run.albedo * color.rgb, opacity) * through;
}

// 0 where a triangle of `stops` (0: none asked for) is in the way, else the product over every
// pane of `tints` crossed, nearest first (`Rays::tint`); neither counts `lamp`'s own. One call
// to `bake_walk`, whichever it asks: a driver inlines each.
fn pane_past(origin: vec3<f32>, dir: vec3<f32>, t_min: f32, t_max: f32, stops: u32, tints: u32, lamp: u32) -> vec3<f32> {
    var share = vec3<f32>(1.0);
    var lo = t_min;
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
        share *= pane_crossing(hit.at, hit.bary);
        lo = hit.t + max(PANE_GAP, hit.t * PANE_GAP);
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
