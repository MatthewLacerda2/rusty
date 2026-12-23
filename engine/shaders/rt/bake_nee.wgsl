#define_import_path rt::bake_nee

// A lightmap bake's next-event estimation on the GPU: `trace::direct::next_event`, its pick
// (`trace::sources::Picks`) and the lamps' weights (`sources::lamp_weight`). WGSL keeps no
// list: the candidates are walked twice in the CPU's order (each grid's global entries, then
// its local ones; lamps before emitters), the second walk drawing the pick, so a pick takes
// the CPU's draws and lands on the CPU's source.

#import rt::bake::BAKE_PI
#import rt::bake_pane::pane_seen_past
#import rt::bake_rng::bake_draw
#import rt::bake_light::{BakeLamp, lamp_arrival, lamp_received, lamp_casts, lamp_reaches, lamp_area_point, bake_luminance, bake_response, LAMP_AREA}
#import rt::bake_area::{arriving, pair_through, Pair, NONE_LIT, BAKE_T_MIN}
#import rt::bake_emit::{emitters, sources, sources_half_lambert, emitter_near, emitter_weight, emitter_arrival, EMIT_GLOBAL}
#import lighting::falloff::light_window

// `Lamp::flags`: listed by the lamp grid everywhere, ahead of the bounded lamps.
const LAMP_GLOBAL: u32 = 2u;

@group(0) @binding(2) var<storage, read> lamps: array<BakeLamp>;

// `nearest_on_rect`: the Area lamp's closest point to `p`.
fn nearest_on_rect(lamp: BakeLamp, p: vec3<f32>) -> vec3<f32> {
    var along = vec2<f32>(0.0);
    let r2 = dot(lamp.right, lamp.right);
    let u2 = dot(lamp.up, lamp.up);
    if r2 > 0.0 {
        along.x = clamp(dot(p - lamp.position, lamp.right) / r2, -0.5, 0.5);
    }
    if u2 > 0.0 {
        along.y = clamp(dot(p - lamp.position, lamp.up) / u2, -0.5, 0.5);
    }
    return lamp.position + lamp.right * along.x + lamp.up * along.y;
}

// `lamp_weight`: exact unshadowed luminance, or a bound for an Area panel.
fn lamp_weight(lamp: BakeLamp, point: vec3<f32>, normal: vec3<f32>) -> f32 {
    let half = sources_half_lambert();
    if lamp.kind == LAMP_AREA {
        if !lamp_reaches(lamp, point) {
            return 0.0;
        }
        var facing = false;
        for (var c = 0u; c < 4u; c++) {
            let u = vec2<f32>(f32(c & 1u), f32(c >> 1u));
            facing = facing || dot(lamp_area_point(lamp, u) - point, normal) > 0.0;
        }
        if !facing && !half {
            return 0.0;
        }
        let window = light_window(distance(point, lamp.position), lamp.range);
        let a = length(lamp.right) * length(lamp.up);
        let near = nearest_on_rect(lamp, point) - point;
        return bake_luminance(lamp.radiance) * a * window / max(dot(near, near), a / BAKE_PI);
    }
    let arrived = lamp_arrival(lamp, point, vec2<f32>(0.0));
    if !arrived.ok {
        return 0.0;
    }
    return bake_luminance(arrived.lit) * bake_response(dot(normal, arrived.to), half);
}

// A candidate's slot: lamps in `0..2L`, emitters after, each kind in two rounds (its grid's
// global entries, then the rest), each round in index order.
fn slots() -> u32 {
    return 2u * (sources.lamp_count + sources.emitter_count);
}

// Which source a slot names: `lamp` true for a lamp, `index` its place.
struct Slot {
    lamp: bool,
    index: u32,
    global: bool,
};

fn slot_of(s: u32) -> Slot {
    let l = sources.lamp_count;
    if s < 2u * l {
        return Slot(true, s % l, s < l);
    }
    let e = s - 2u * l;
    let n = sources.emitter_count;
    return Slot(false, e % n, e < n);
}

// The slot's pick weight, 0 where the CPU's list leaves it out.
fn weigh(s: u32, point: vec3<f32>, normal: vec3<f32>, want_lamps: bool, want_emitters: bool) -> f32 {
    let slot = slot_of(s);
    var w = 0.0;
    if slot.lamp {
        let lamp = lamps[slot.index];
        let global = (lamp.flags & LAMP_GLOBAL) != 0u;
        if want_lamps && global == slot.global {
            w = lamp_weight(lamp, point, normal);
        }
    } else {
        let global = (emitters[slot.index].flags & EMIT_GLOBAL) != 0u;
        let listed = select(emitter_near(slot.index, point), true, global);
        if want_emitters && global == slot.global && listed {
            w = emitter_weight(slot.index, point, normal);
        }
    }
    return select(0.0, w, w > 0.0);
}

// Emitter `k`'s slot in the round it is listed in.
fn emitter_slot(k: u32) -> u32 {
    let global = (emitters[k].flags & EMIT_GLOBAL) != 0u;
    return 2u * sources.lamp_count + k + select(sources.emitter_count, 0u, global);
}

// `Picks::chance` of emitter `k` in the pick made at `point`, whose weights summed to `total`.
fn emitter_chance(k: u32, point: vec3<f32>, normal: vec3<f32>, total: f32, listed: bool) -> f32 {
    if !listed || total <= 0.0 {
        return 0.0;
    }
    return weigh(emitter_slot(k), point, normal, false, true) / total;
}

// `balance`: this estimator's share of a multiple-importance pair.
fn balance(mine: f32, theirs: f32) -> f32 {
    return select(0.0, mine / (mine + theirs), mine + theirs > 0.0);
}

// What one next event gathers, and its pick's total weight (`Picks::total`, 0 when none).
struct Event {
    lit: Pair,
    total: f32,
};

// `Tracer::next_event`: one source picked by weight, its light over the pick's chance.
fn next_event(point: vec3<f32>, normal: vec3<f32>, want_lamps: bool, want_emitters: bool) -> Event {
    var total = 0.0;
    var last = 0u;
    let count = slots();
    for (var s = 0u; s < count; s++) {
        let w = weigh(s, point, normal, want_lamps, want_emitters);
        if w > 0.0 {
            total += w;
            last = s;
        }
    }
    if !(total <= 3.40282347e38) {
        total = 0.0;
    }
    if total <= 0.0 {
        return Event(NONE_LIT, total);
    }
    var u = bake_draw() * total;
    var picked = last;
    var chosen = 0.0;
    for (var s = 0u; s < count; s++) {
        let w = weigh(s, point, normal, want_lamps, want_emitters);
        if w > 0.0 {
            if u < w {
                picked = s;
                chosen = w;
                break;
            }
            u -= w;
        }
    }
    if chosen == 0.0 {
        chosen = weigh(last, point, normal, want_lamps, want_emitters);
    }
    let chance = chosen / total;
    let slot = slot_of(picked);
    var lit = NONE_LIT;
    if slot.lamp {
        let lamp = lamps[slot.index];
        var u2 = vec2<f32>(0.0);
        if lamp.kind == LAMP_AREA {
            u2.x = bake_draw();
            u2.y = bake_draw();
        }
        let a = lamp_received(lamp, point, normal, u2, 1.0, sources_half_lambert());
        if lamp_casts(a) {
            lit = pair_through(a, arriving(slot.index, point, a));
        }
    } else {
        let x = bake_draw();
        let y = bake_draw();
        let u3 = vec3<f32>(x, y, bake_draw());
        let a = emitter_arrival(slot.index, point, normal, u3);
        var share = 1.0;
        if a.ok {
            share = balance(chance * a.pdf, dot(normal, a.to) / BAKE_PI);
        }
        let casts = a.ok && max(max(a.lit.x, a.lit.y), a.lit.z) > 0.0;
        if casts {
            let past = a.lit * pane_seen_past(point, a.to, BAKE_T_MIN, a.d);
            lit = Pair(past * share, (a.to * bake_luminance(past)) * share);
        }
    }
    return Event(Pair(lit.e / chance, lit.dir / chance), total);
}
