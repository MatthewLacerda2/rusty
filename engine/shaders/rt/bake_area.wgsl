#define_import_path rt::bake_area

// One texel's direct light from its lights (`lighting::lightmap::trace::own`): a lamp's one
// shadow ray, and an Area light's strata, probed and checked (`trace::check`). Draws from
// `rt::bake_rng`'s private stream, as the CPU draws from the texel's `Rng`.

#import rt::bake_pane::pane_reaching
#import rt::bake_rng::{bake_jitter, bake_below}
#import rt::bake_light::{BakeLamp, Arrived, lamp_received, lamp_casts, bake_luminance}

// `trace::T_MIN`, world units.
const BAKE_T_MIN: f32 = 1e-4;
// `area::PROBE` and `own::BLOCKS`.
const PROBE: u32 = 4u;
const BLOCKS: u32 = 16u;
// `check::LIT_CHECKS` and `HIDDEN_CHECKS`.
const LIT_CHECKS: u32 = 4u;
const HIDDEN_CHECKS: u32 = 32u;
const INSET: f32 = 0.015625;
const NO_CELL: u32 = 0xffffffffu;
const VERDICT_CAST: u32 = 0u;
const VERDICT_LIT: u32 = 1u;
const VERDICT_HIDDEN: u32 = 2u;

// The share of `a`, the light of the lamp at `at`, that arrives at `point`.
fn arriving(at: u32, point: vec3<f32>, a: Arrived) -> vec3<f32> {
    return pane_reaching(at, point, a.to, BAKE_T_MIN, a.d);
}

// A light's share of one texel: its light and its direction weighted by luminance.
struct Pair {
    e: vec3<f32>,
    dir: vec3<f32>,
};

const NONE_LIT: Pair = Pair(vec3<f32>(0.0), vec3<f32>(0.0));

fn pair_of(a: Arrived) -> Pair {
    return Pair(a.lit, a.to * bake_luminance(a.lit));
}

const STOPPED: vec3<f32> = vec3<f32>(0.0);
const CLEAR: vec3<f32> = vec3<f32>(1.0);

// `Tracer::arriving`.
fn pair_through(a: Arrived, share: vec3<f32>) -> Pair {
    if all(share == STOPPED) {
        return NONE_LIT;
    }
    return pair_of(Arrived(a.ok, a.to, a.d, a.lit * share));
}

fn pair_add(x: Pair, y: Pair) -> Pair {
    return Pair(x.e + y.e, x.dir + y.dir);
}

// `Tracer::own_lamp`: shadowed by what blocks.
fn own_lamp(
    lamp: BakeLamp,
    at: u32,
    point: vec3<f32>,
    normal: vec3<f32>,
    u: vec2<f32>,
    weight: f32,
    half: bool,
) -> Pair {
    let a = lamp_received(lamp, point, normal, u, weight, half);
    if lamp_casts(a) {
        return pair_through(a, arriving(at, point, a));
    }
    return NONE_LIT;
}

// `area::block_span`: the cells of block `b` along one side, `[x, y)`.
fn block_span(b: u32, m: u32) -> vec2<u32> {
    return vec2<u32>((b * m + PROBE - 1u) / PROBE, ((b + 1u) * m + PROBE - 1u) / PROBE);
}

// `area::block_of`.
fn block_of(k: u32, m: u32) -> u32 {
    return (k / m * PROBE / m) * PROBE + k % m * PROBE / m;
}

fn cell_point(k: u32, m: u32, j: vec2<f32>) -> vec2<f32> {
    return (vec2<f32>(f32(k % m), f32(k / m)) + j) / f32(m);
}

// One Area light at one texel: `own::Set`.
struct Set {
    lamp: BakeLamp,
    at: u32,
    point: vec3<f32>,
    normal: vec3<f32>,
    m: u32,
    weight: f32,
    half: bool,
};

var<private> picks: array<u32, BLOCKS>;
var<private> checks: array<vec2<u32>, BLOCKS>;
var<private> passed: u32;
var<private> blocked: u32;
var<private> tally: Pair;

fn received(s: Set, u: vec2<f32>) -> Arrived {
    return lamp_received(s.lamp, s.point, s.normal, u, s.weight, s.half);
}

// `Tracer::probe_ray`.
fn probe_ray(s: Set, u: vec2<f32>, counts: bool) {
    let a = received(s, u);
    if !lamp_casts(a) {
        return;
    }
    // Through a pane it counts as both.
    let share = arriving(s.at, s.point, a);
    blocked += u32(any(share != CLEAR));
    if all(share == STOPPED) {
        return;
    }
    passed += 1u;
    if counts {
        tally = pair_add(tally, pair_through(a, share));
    }
}

// `Tracer::probe_points`: one cell a block, into `picks`.
fn probe_points(s: Set) {
    let m = s.m;
    for (var b = 0u; b < BLOCKS; b++) {
        let x = block_span(b % PROBE, m);
        let y = block_span(b / PROBE, m);
        let w = x.y - x.x;
        let q = bake_below(w * (y.y - y.x));
        picks[b] = (y.x + q / w) * m + x.x + q % w;
        probe_ray(s, cell_point(picks[b], m, bake_jitter()), true);
    }
}

// `check::spread`'s `apart`: in no row and no column of the cells taken.
fn apart(c: u32, taken: array<u32, 3>, t: u32, m: u32) -> bool {
    for (var h = 0u; h < t; h++) {
        if taken[h] % m == c % m || taken[h] / m == c / m {
            return false;
        }
    }
    return true;
}

fn held(c: u32, taken: array<u32, 3>, t: u32) -> bool {
    for (var h = 0u; h < t; h++) {
        if taken[h] == c {
            return true;
        }
    }
    return false;
}

// `check::spread`: `take` more cells of block `b` past its pick, apart where they can be.
fn spread(b: u32, m: u32, take: u32) -> vec2<u32> {
    let x = block_span(b % PROBE, m);
    let y = block_span(b / PROBE, m);
    let wide = x.y - x.x > 2u && y.y - y.x > 2u;
    var taken = array<u32, 3>(picks[b], NO_CELL, NO_CELL);
    for (var t = 1u; t <= take; t++) {
        var strict = false;
        for (var cy = y.x; cy < y.y && wide && !strict; cy++) {
            for (var cx = x.x; cx < x.y; cx++) {
                if apart(cy * m + cx, taken, t, m) {
                    strict = true;
                    break;
                }
            }
        }
        var n = 0u;
        for (var cy = y.x; cy < y.y; cy++) {
            for (var cx = x.x; cx < x.y; cx++) {
                let c = cy * m + cx;
                n += u32(!held(c, taken, t) && (!strict || apart(c, taken, t, m)));
            }
        }
        let pick = bake_below(n);
        var seen = 0u;
        for (var cy = y.x; cy < y.y; cy++) {
            for (var cx = x.x; cx < x.y; cx++) {
                let c = cy * m + cx;
                if !held(c, taken, t) && (!strict || apart(c, taken, t, m)) {
                    if seen == pick {
                        taken[t] = c;
                    }
                    seen += 1u;
                }
            }
        }
    }
    return vec2<u32>(taken[1], taken[2]);
}

// `check::check_cells`, into `checks`.
fn check_cells(m: u32, lit_all: bool) {
    for (var b = 0u; b < BLOCKS; b++) {
        checks[b] = vec2<u32>(NO_CELL);
    }
    if lit_all {
        for (var quadrant = 0u; quadrant < 4u; quadrant++) {
            let bx = quadrant % 2u * 2u + bake_below(2u);
            let by = quadrant / 2u * 2u + bake_below(2u);
            let b = by * PROBE + bx;
            checks[b] = spread(b, m, 1u);
        }
    } else {
        for (var b = 0u; b < BLOCKS; b++) {
            checks[b] = spread(b, m, 2u);
        }
    }
}

fn unshadowed(s: Set, u: vec2<f32>) -> Pair {
    let a = received(s, u);
    if lamp_casts(a) {
        return pair_of(a);
    }
    return NONE_LIT;
}

// `Tracer::breaks`.
fn breaks(s: Set, u: vec2<f32>, seen: bool) -> bool {
    let a = received(s, u);
    return a.ok && any(arriving(s.at, s.point, a) != select(STOPPED, CLEAR, seen));
}

// `Tracer::rest`: every cell the probe left, by its verdict; a check that disagrees casts
// them all again, drawing on from where it stopped.
fn rest(s: Set, first: u32, probed: bool) -> Pair {
    var verdict = first;
    var sum = NONE_LIT;
    var k = 0u;
    let cells = s.m * s.m;
    loop {
        if k >= cells {
            break;
        }
        let block = block_of(k, s.m);
        if probed && picks[block] == k {
            k += 1u;
            continue;
        }
        let u = cell_point(k, s.m, bake_jitter());
        var p = NONE_LIT;
        if verdict == VERDICT_CAST {
            p = own_lamp(s.lamp, s.at, s.point, s.normal, u, s.weight, s.half);
        } else {
            let seen = verdict == VERDICT_LIT;
            let checked = checks[block].x == k || checks[block].y == k;
            var l = NONE_LIT;
            if seen || checked {
                l = unshadowed(s, u);
            }
            let has = any(l.e != vec3<f32>(0.0));
            if checked && has && breaks(s, u, seen) {
                verdict = VERDICT_CAST;
                sum = NONE_LIT;
                k = 0u;
                continue;
            }
            if seen {
                p = l;
            }
        }
        sum = pair_add(sum, p);
        k += 1u;
    }
    return sum;
}

// `own::probes`.
fn probes(m: u32) -> bool {
    return m >= PROBE && m * m > 4u + BLOCKS + max(LIT_CHECKS, HIDDEN_CHECKS);
}

// `Tracer::area`: one Area light over `m × m` strata, probed first when `probe` and there
// are cells enough.
fn area(
    lamp: BakeLamp,
    at: u32,
    point: vec3<f32>,
    normal: vec3<f32>,
    m: u32,
    half: bool,
    probe: bool,
) -> Pair {
    let s = Set(lamp, at, point, normal, m, 1.0 / f32(m * m), half);
    if !probe || !probes(m) {
        return rest(s, VERDICT_CAST, false);
    }
    passed = 0u;
    blocked = 0u;
    tally = NONE_LIT;
    probe_ray(s, vec2<f32>(INSET, INSET), false);
    probe_ray(s, vec2<f32>(1.0 - INSET, INSET), false);
    probe_ray(s, vec2<f32>(INSET, 1.0 - INSET), false);
    probe_ray(s, vec2<f32>(1.0 - INSET, 1.0 - INSET), false);
    probe_points(s);
    var verdict = VERDICT_CAST;
    if passed > 0u && blocked == 0u {
        verdict = VERDICT_LIT;
    } else if passed == 0u && blocked > 0u {
        verdict = VERDICT_HIDDEN;
    }
    for (var b = 0u; b < BLOCKS; b++) {
        checks[b] = vec2<u32>(NO_CELL);
    }
    if verdict != VERDICT_CAST {
        check_cells(m, verdict == VERDICT_LIT);
    }
    return pair_add(tally, rest(s, verdict, true));
}

