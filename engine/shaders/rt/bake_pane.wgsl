#define_import_path rt::bake_pane

// What a lightmap bake's ray keeps past the panes it crosses (`lighting::lightmap::rays::across`):
// exactly 0 where something stops it, exactly 1 where nothing tints it.

#import rt::bake::{bake_header, bake_tris, bake_runs, bake_corner_color, bake_walk, bake_hidden, bake_shaded, BAKE_DIMS, BAKE_FILTERS, BAKE_LAMPLESS, BAKE_NONE, BAKE_RUN, RUN_MULTIPLIES}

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

// `Rays::tint`: the product over every pane of `need` crossed but `lamp`'s own, nearest first.
fn pane_tint(origin: vec3<f32>, dir: vec3<f32>, t_min: f32, t_max: f32, need: u32, lamp: u32) -> vec3<f32> {
    var share = vec3<f32>(1.0);
    var lo = t_min;
    while bake_header.panes != 0u && any(share != vec3<f32>(0.0)) {
        let hit = bake_walk(origin, dir, lo, t_max, need, false, lamp);
        if hit.at == BAKE_NONE {
            break;
        }
        share *= pane_crossing(hit.at, hit.bary);
        lo = hit.t + max(PANE_GAP, hit.t * PANE_GAP);
    }
    return share;
}

// `Rays::reaching`.
fn pane_reaching(lamp: u32, o: vec3<f32>, d: vec3<f32>, t_min: f32, t_max: f32) -> vec3<f32> {
    if bake_shaded(lamp, o, d, t_min, t_max) {
        return vec3<f32>(0.0);
    }
    return pane_tint(o, d, t_min, t_max, BAKE_DIMS, lamp);
}

// `Rays::filtered`.
fn pane_filtered(o: vec3<f32>, d: vec3<f32>, t_min: f32, t_max: f32) -> vec3<f32> {
    return pane_tint(o, d, t_min, t_max, BAKE_FILTERS, BAKE_LAMPLESS);
}

// `Rays::seen_past`.
fn pane_seen_past(o: vec3<f32>, d: vec3<f32>, t_min: f32, t_max: f32) -> vec3<f32> {
    if bake_hidden(o, d, t_min, t_max) {
        return vec3<f32>(0.0);
    }
    return pane_filtered(o, d, t_min, t_max);
}
