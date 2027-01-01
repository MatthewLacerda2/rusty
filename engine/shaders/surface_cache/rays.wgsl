// A patch's rays: a few new ones, one aimed at a small glow, and earlier ones traced again to see
// what changed.

#import lighting::ambient::ambient_incoming
#import lighting::screen_space::tangents
#import lighting::sh::{sh1_irradiance, sh1_light}
#import numeric::finite3
#import rt::shade::{glow_of, rays_lighting, shade_diffuse, RAY_OFFSET}
#import rt::trace::{hit_found, trace_closest}
#import surface_cache::bounce::{Bounced, bounced, keep_bounce, landed, NO_BOUNCE, passed}
#import surface_cache::cache::cache
#import surface_cache::held::holds
#import surface_cache::keep::{keep, patches, rested}
#import surface_cache::look::walls_about
#import surface_cache::patch::{alive, IDLE, idles, offered, rays_of, skips, turn_of}
#import surface_cache::fit::{is_new, is_settled, rests, watches, woken}
#import surface_cache::change::{change, change_glows, change_rest, Change, glows_changed, LIKE, told}
#import surface_cache::glows::{aim, unaimed}
#import surface_cache::lamps::lamp_light
#import surface_cache::random::{chance, pcg}
#import surface_cache::rings::{cell_size, ring_of}
#import surface_cache::tint::{pack_tint, sum_of, unpack_tint}

// Metres: past any level's far wall.
const REACH: f32 = 10000.0;
// Metres a hit is read over, by the ray's.
const CONE: f32 = 1.0;

// Never by its slot.
fn seed_of(cell: vec3<i32>, side: u32) -> vec2<u32> {
    let c = vec3<u32>(cell);
    let a = pcg(c.x + pcg(c.y + pcg(c.z + pcg(side))));
    return vec2<u32>(a, pcg(a));
}

// Roberts' R2 sequence, as fractions of 2^32, whose steps wrap exactly.
fn sequence(seed: vec2<u32>, i: u32) -> vec2<u32> {
    return seed + i * vec2<u32>(3242174889u, 2447445414u);
}

fn fractions(at: vec2<u32>) -> vec2<f32> {
    return vec2<f32>(at >> vec2<u32>(8u)) / 16777216.0;
}

fn direction(at: vec2<u32>, tb: mat2x3<f32>, n: vec3<f32>) -> vec3<f32> {
    let u = fractions(at);
    let phi = u.x * 6.2831853;
    let across = sqrt(max(1.0 - u.y * u.y, 0.0));
    return tb[0] * (cos(phi) * across) + tb[1] * (sin(phi) * across) + n * u.y;
}

// A NaN or an infinity would stay in the patch.
fn sane(c: vec3<f32>) -> vec3<f32> {
    return select(vec3<f32>(0.0), c, finite3(c));
}

// No object's slot.
const ANY: u32 = 0xffffffffu;

struct Gathered {
    // On its first bounce.
    light: vec3<f32>,
    // On a later one.
    bounce: Bounced,
};

// `wide`: as `aim`'s. `sought_slot`: the object it is aimed at, for its glow alone.
fn gathered(slot: u32, origin: vec3<f32>, wide: f32, d: vec3<f32>, at: vec2<u32>, sought_slot: u32) -> Gathered {
    let hit = trace_closest(origin, d, REACH);
    if (sought_slot != ANY) {
        if (!hit_found(hit) || hit.slot != sought_slot) {
            return Gathered(vec3<f32>(0.0), NO_BOUNCE);
        }
        return Gathered(sane(glow_of(hit, origin, d, hit.t * CONE)), NO_BOUNCE);
    }
    if (!hit_found(hit)) {
        return Gathered(ambient_incoming(rays_lighting.ambient, d), NO_BOUNCE);
    }
    let lit = shade_diffuse(hit, origin, d, hit.t * CONE);
    var glow = lit.glow;
    if (any(glow > vec3<f32>(0.0))) {
        glow *= unaimed(vec4<f32>(origin, wide), hit.slot);
    }
    let lamps = lit.albedo * lamp_light(lit.p, lit.n, lit.paged, at);
    let b = bounced(slot, lit);
    return Gathered(sane(lit.color + glow + lamps), Bounced(sane(b.light), sane(b.moved), b.stirred));
}

fn brought(c: vec3<f32>, d: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    return max(c * dot(sh1_light(d), vec4<f32>(1.0, n)), vec3<f32>(0.0));
}

// Of a cell: nearer than that, a small glow is softened (`glows.wgsl`).
const NEAR_GLOW: f32 = 0.5;

// Of a change, what a patch lit by what changed passes on.
const SPREADS: f32 = 0.7;
// Past what a tint in a word rounds off, or a ray as bright as the one held would take its place.
const SURER: f32 = 1.01;
// Frames a dimmer ray is kept for, about.
const REFRESH: f32 = 32.0;

fn add(to: ptr<function, array<vec4<f32>, 3>>, c: vec3<f32>, basis: vec4<f32>) {
    for (var k = 0u; k < 3u; k++) {
        (*to)[k] += basis * c[k];
    }
}

@compute @workgroup_size(64)
fn cs_ray(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= arrayLength(&patches)) {
        return;
    }
    var p = patches[id.x];
    landed[id.x].normal = vec3<f32>(0.0);
    if (!alive(p) || !holds(id.x)) {
        return;
    }
    if (skips(p)) {
        rested(id.x);
        return;
    }
    let rays = rays_of(p);
    let calm = is_settled(p);
    var resting = rests(p);
    let slowed = select(cache.frame, cache.frame / IDLE, idles(p));
    let since = turn_of(p) % cache.rest;
    let in_turn = calm && since == 0u;
    var frame = select(slowed, cache.frame / cache.rest, in_turn);
    let tb = tangents(p.normal);
    let off = RAY_OFFSET * max(cell_size(ring_of(p.side)) * 2.0, 1.0);
    let origin = p.position + cache.origin.xyz + p.normal * off;
    let seed = seed_of(p.cell, p.side);
    patches[id.x].walls = walls_about(p, origin);
    let settled = sh1_irradiance(p.light, p.normal);
    let shown = settled.r + settled.g + settled.b;
    // Of it, what no quarter's brightest source nor small glow brings.
    let rest = max(shown - dot(p.carried, vec4<f32>(1.0)) - p.glowed, 0.0);
    // In turns, but first where a brighter ray was met, or a source's growth would go unseen.
    var turn = slowed & 3u;
    var brighter = 0.0;
    var brightest = 0u;
    var brightest_tint = vec3<f32>(0.0);
    var seen = Change(0.0, 0.0, 0.0);
    var light = array<vec4<f32>, 3>();
    var bounce = array<vec4<f32>, 3>();
    var moved = array<vec4<f32>, 3>();
    var carried = vec4<f32>(0.0);
    var dim = 0.0;
    var glowed = 0.0;
    // Of the bounced light, then all of it.
    var stirred = vec2<f32>(0.0);
    var dimmer = vec2<u32>(0u);
    let wide = cell_size(ring_of(p.side)) * NEAR_GLOW;
    let aimed = aim(vec4<f32>(origin, wide), p.normal, fractions(sequence(seed.yx, frame)), chance(seed, frame));
    if (resting && glows_changed(p, aimed.all)) {
        resting = false;
        frame = cache.frame;
    }
    // The aimed ray, the frame's, the watched and the dimmer: `gathered` is compiled once.
    for (var k = select(0u, rays + 1u, resting); k <= rays + 2u; k++) {
        let i = k - 1u;
        var number = frame * rays + i;
        if (k == 0u) {
            if (aimed.weight == 0.0) {
                continue;
            }
        } else if (i == rays) {
            if (watches(p, turn)) {
                number = p.watched[turn];
            } else if (resting) {
                number = cache.frame * rays;
            } else {
                break;
            }
        } else if (i > rays) {
            if (seen.share == 0.0 || sum_of(unpack_tint(p.dimmer.y)) <= 1e-6) {
                break;
            }
            number = p.dimmer.x;
        }
        let at = sequence(seed, number);
        let d = select(direction(at, tb, p.normal), aimed.d, k == 0u);
        let found = gathered(id.x, origin, wide, d, at, select(ANY, aimed.slot, k == 0u));
        if (k == 0u) {
            add(&light, found.light, sh1_light(d) * aimed.weight);
            glowed = sum_of(brought(found.light, d, p.normal)) * aimed.weight;
            continue;
        }
        let c = found.light;
        let tint = brought(c, d, p.normal);
        let own = sum_of(tint);
        if (i == rays && resting) {
            var wakes = passed(found.bounce);
            if (watches(p, turn)) {
                wakes = told(&p, turn, tint) || wakes;
            } else if (own > 1e-6) {
                wakes = wakes || !watches(p, at.x >> 30u);
            }
            if (!wakes) {
                break;
            }
            resting = false;
            frame = cache.frame;
            // Wraps to 0.
            k = 0xffffffffu;
            continue;
        }
        if (i == rays) {
            seen = change(&p, turn, tint);
            continue;
        }
        if (i > rays) {
            seen = change_rest(&p, seen, rest, tint);
            break;
        }
        let quarter = at.x >> 30u;
        let held = sum_of(unpack_tint(p.brought[quarter]));
        if (own > max(held * SURER, brighter)) {
            turn = quarter;
            brighter = own;
            brightest = number;
            brightest_tint = tint;
        }
        if (own > held * LIKE) {
            carried[quarter] += own / f32(rays);
        } else {
            dim += own;
            if (chance(at, 0u) * dim < own) {
                dimmer = vec2<u32>(number, pack_tint(tint));
            }
        }
        let basis = sh1_light(d) / f32(rays);
        add(&light, c, basis);
        add(&bounce, found.bounce.light, basis);
        add(&moved, found.bounce.moved, basis * select(1.0, f32(cache.rest), in_turn));
        let read = sum_of(found.bounce.light);
        stirred += vec2<f32>(found.bounce.stirred * read, read);
    }
    if (resting) {
        patches[id.x].stirred = 0.0;
        return;
    }
    let watched = sum_of(unpack_tint(p.brought[turn]));
    if (brighter > watched * SURER) {
        if (calm && is_new(brighter, watched, shown)) {
            p.variance.w = woken(p.variance.w);
        }
        if (watched < brighter * LIKE) {
            p.carried[turn] = 0.0;
            carried[turn] = brighter / f32(rays);
        }
        p.watched[turn] = brightest;
        p.brought[turn] = pack_tint(brightest_tint);
    }
    let due = dim > chance(vec2<u32>(frame) ^ seed, 1u) * rest * REFRESH * f32(rays);
    if (dim > 0.0 && (due || sum_of(unpack_tint(p.dimmer.y)) <= 1e-6)) {
        p.dimmer = dimmer;
    }
    seen = change_glows(&p, seen, aimed.all);
    let gone = seen.size / max(max(shown, shown + seen.by), 1e-6);
    let part = min(seen.share, gone);
    p.stirred = max(part, SPREADS * stirred.x / max(stirred.y, 1e-6));
    let was = offered(p, p.normal);
    keep_bounce(&p, bounce, moved);
    keep(id.x, p, light, carried, glowed, part, was, select(1.0, f32(cache.rest - since), calm && is_settled(p)));
}
