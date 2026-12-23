#define_import_path rt::bake_glow

// What a lightmap bake's bounce ray sees glow (`lighting::lightmap::trace::glow`): the emitter
// it lands on, and every one that stops no ray (`BAKE_GLOWS`) it crosses on the way.

#import rt::bake::{bake_header, bake_nodes, bake_tris, bake_enters, bake_triangle, bake_face_of, bake_point_of, bake_run_of, bake_side, BAKE_GLOWS, BAKE_NONE, BAKE_PI, BAKE_STACK, BakeHit}
#import rt::bake_light::LAMP_EMIT_OFFSET
#import rt::bake_area::BAKE_T_MIN
#import rt::bake_emit::{emitters, emitter_pdf, emitter_radiance, EMIT_TWO_SIDED}
#import rt::bake_pane::pane_filtered
#import rt::bake_nee::{emitter_chance, balance}

// The last next event's place and pick, which `glow` weighs a hit emitter against.
struct Last {
    point: vec3<f32>,
    normal: vec3<f32>,
    total: f32,
    with_emitters: bool,
};

// `Tracer::glow`: what a bounce ray sees of the emitter it lands on, weighed against the
// chance the last next event had of picking it.
fn glow(hit: BakeHit, last: Last, dir: vec3<f32>) -> vec3<f32> {
    let run = bake_run_of(hit);
    let k = run.emitter;
    if k == BAKE_NONE {
        return vec3<f32>(0.0);
    }
    let face = bake_face_of(hit);
    let len = length(face);
    let unit = select(vec3<f32>(0.0), face / len, len > 0.0 && len <= 3.40282347e38);
    let front = -dot(dir, unit);
    let cos_emit = select(front, abs(front), (emitters[k].flags & EMIT_TWO_SIDED) != 0u);
    let chance = emitter_chance(k, last.point, last.normal, last.total, last.with_emitters);
    let light = chance * emitter_pdf(k, distance(bake_point_of(hit), last.point), cos_emit);
    return emitter_radiance(k, bake_tris[hit.at].tri - run.first, hit.bary) * balance(dot(last.normal, dir) / BAKE_PI, light);
}

// `Tracer::crossed`: the glow of each such emitter from `origin` to a little past `reach`, the
// distance the ray ends at. Ask only where `bake_header.glowing` is not 0.
fn crossed(origin: vec3<f32>, dir: vec3<f32>, reach: f32, last: Last) -> vec3<f32> {
    let o = origin + dir * BAKE_T_MIN;
    let far = reach + LAMP_EMIT_OFFSET - BAKE_T_MIN;
    let inv = 1.0 / select(dir, vec3<f32>(1e-30), abs(dir) < vec3<f32>(1e-30));
    var sum = vec3<f32>(0.0);
    var stack: array<u32, BAKE_STACK>;
    var sp = 0u;
    var at = bake_header.root;
    loop {
        let n = bake_nodes[at];
        let entered = bake_enters(o, inv, n, far) < 3.0e38;
        if entered && n.count == 0u && sp < BAKE_STACK {
            stack[sp] = n.first + 1u;
            sp += 1u;
            at = n.first;
            continue;
        }
        if entered {
            for (var k = n.first; k < n.first + n.count; k++) {
                if (bake_tris[k].word & BAKE_GLOWS) == 0u {
                    continue;
                }
                let found = bake_triangle(o, dir, bake_tris[k], far);
                let hit = BakeHit(found.x + BAKE_T_MIN, k, found.yz);
                if found.x > 0.0 && bake_side(hit, dir) != 0.0 {
                    let before = hit.t - LAMP_EMIT_OFFSET;
                    sum += glow(hit, last, dir) * pane_filtered(origin, dir, BAKE_T_MIN, before);
                }
            }
        }
        if sp == 0u {
            break;
        }
        sp -= 1u;
        at = stack[sp];
    }
    return sum;
}
