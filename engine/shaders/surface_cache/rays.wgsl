// A patch's rays go into a short mean, which follows a change, and a long, still one, which
// lights the surface and starts over on a change.

#import lighting::ambient::ambient_incoming
#import lighting::screen_space::tangents
#import lighting::sh::{sh1_irradiance, sh1_light}
#import numeric::finite3
#import rt::shade::{glow_of, rays_lighting, shade_diffuse, RAY_OFFSET}
#import rt::trace::{hit_found, trace_closest}
#import surface_cache::bounce::{Bounced, bounced, entries, keep_bounce, landed}
#import surface_cache::cache::cache
#import surface_cache::patch::{alive, IDLE, idles, offered, Patch, rays_of}
#import surface_cache::change::{change, change_glows, change_rest, Change, LIKE}
#import surface_cache::glows::{aim, sought}
#import surface_cache::lamps::lamp_light
#import surface_cache::random::{chance, pcg}
#import surface_cache::rings::{entry_of, Key, NONE, ring_of}

@group(1) @binding(0) var<storage, read_write> patches: array<Patch>;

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

// `sought_slot`: the object it is aimed at, for its glow alone.
fn gathered(slot: u32, origin: vec3<f32>, d: vec3<f32>, at: vec2<u32>, sought_slot: u32) -> Gathered {
    let hit = trace_closest(origin, d, REACH);
    if (sought_slot != ANY) {
        let none = Bounced(vec3<f32>(0.0), vec3<f32>(0.0));
        if (!hit_found(hit) || hit.slot != sought_slot) {
            return Gathered(vec3<f32>(0.0), none);
        }
        return Gathered(sane(glow_of(hit, origin, d, hit.t * CONE)), none);
    }
    if (!hit_found(hit)) {
        return Gathered(ambient_incoming(rays_lighting.ambient, d), Bounced(vec3<f32>(0.0), vec3<f32>(0.0)));
    }
    let lit = shade_diffuse(hit, origin, d, hit.t * CONE);
    var glow = lit.glow;
    if (any(glow > vec3<f32>(0.0)) && sought(origin, hit.slot)) {
        glow = vec3<f32>(0.0);
    }
    let lamps = lit.albedo * lamp_light(lit.p, lit.n, lit.paged, at);
    let b = bounced(slot, lit);
    return Gathered(sane(lit.color + glow + lamps), Bounced(sane(b.light), sane(b.moved)));
}

// Deviations of the recent light's mean the settled may stand off by.
const NOISE: f32 = 4.0;
// A share of the settled light, never a change.
const SAME: f32 = 0.02;
// Frames the short mean stands for once the long takes it.
const RESTART: f32 = 5.0;

fn brought(c: vec3<f32>, d: vec3<f32>, n: vec3<f32>) -> f32 {
    return (c.r + c.g + c.b) * dot(sh1_light(d), vec4<f32>(1.0, n));
}

// Frames a dimmer ray is kept for, about.
const REFRESH: f32 = 32.0;

fn keep(slot: u32, was: Patch, light: array<vec4<f32>, 3>, carried: vec4<f32>, glowed: f32, changed: f32, read_before: vec3<f32>) {
    var p = was;
    var held = p.variance.w;
    // 5% of a light put out is left in half a second.
    if (held * changed * changed > 1.5) {
        held = 1.5 / (changed * changed);
        p.recent = p.light;
    }
    let even = 1.0 / (held + 1.0);
    let quick = max(even, cache.blend);
    let slow = max(even, cache.screen.z);
    let now = sh1_irradiance(light, p.normal);
    let off = now - sh1_irradiance(p.recent, p.normal);
    for (var c = 0u; c < 3u; c++) {
        p.recent[c] = mix(p.recent[c], light[c], quick);
        p.light[c] = mix(p.light[c], light[c], slow);
    }
    // Over the same frames as `light`.
    p.carried = mix(p.carried, carried, slow);
    p.glowed = mix(p.glowed, glowed, slow);
    let recent = sh1_irradiance(p.recent, p.normal);
    let settled = sh1_irradiance(p.light, p.normal);
    let variance = mix(p.variance.rgb, off * (now - recent), max(even, cache.blend * 0.25));
    let mean = sqrt(max(variance, vec3<f32>(0.0)) * cache.blend / (2.0 - cache.blend));
    held = min(held + 1.0, 1.0 / cache.screen.z);
    if (any(abs(recent - settled) > mean * NOISE + settled * SAME + 1e-4)) {
        p.light = p.recent;
        let sum = max(settled.r + settled.g + settled.b, 1e-6);
        let by = (recent.r + recent.g + recent.b) / sum;
        p.carried *= by;
        p.glowed *= by;
        held = RESTART;
    }
    // Short of the wrap.
    p.blended = min(p.blended + 1u, 1u << 16u);
    patches[slot].moved = vec4<f32>(offered(p, p.normal) - read_before, 0.0);
    patches[slot].blended = p.blended;
    patches[slot].light = p.light;
    patches[slot].recent = p.recent;
    patches[slot].variance = vec4<f32>(variance, held);
    patches[slot].watched = p.watched;
    patches[slot].brought = p.brought;
    patches[slot].carried = p.carried;
    patches[slot].dimmer = p.dimmer;
    patches[slot].glows = p.glows;
    patches[slot].bounce = p.bounce;
    patches[slot].bounce_recent = p.bounce_recent;
    patches[slot].bounce_variance = p.bounce_variance;
    patches[slot].bounce_frames = p.bounce_frames;
    patches[slot].glowed = p.glowed;
}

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
    let entry = entry_of(Key(p.cell, p.side));
    if (!alive(p) || entry == NONE || entries[entry] != id.x + 1u) {
        return;
    }
    let rays = rays_of(p);
    if (rays == 0u) {
        // Told once.
        patches[id.x].moved = vec4<f32>(0.0);
        return;
    }
    let frame = select(cache.frame, cache.frame / IDLE, idles(p));
    let tb = tangents(p.normal);
    let off = RAY_OFFSET * f32(1u << ring_of(p.side));
    let origin = p.position + cache.origin.xyz + p.normal * off;
    let seed = seed_of(p.cell, p.side);
    let settled = sh1_irradiance(p.light, p.normal);
    let shown = settled.r + settled.g + settled.b;
    // Of it, what no quarter's brightest source nor small glow brings.
    let rest = max(shown - dot(p.carried, vec4<f32>(1.0)) - p.glowed, 0.0);
    // In turns, but first where a brighter ray was met, or a source's growth would go unseen.
    var turn = frame & 3u;
    var brighter = 0.0;
    var brightest = 0u;
    var seen = Change(0.0, 0.0, 0.0);
    var light = array<vec4<f32>, 3>();
    var bounce = array<vec4<f32>, 3>();
    var moved = array<vec4<f32>, 3>();
    var carried = vec4<f32>(0.0);
    var dim = 0.0;
    var glowed = 0.0;
    var dimmer = vec2<u32>(0u);
    let aimed = aim(origin, p.normal, fractions(sequence(seed.yx, frame)), chance(seed, frame));
    // The aimed ray, the frame's, the watched and the dimmer: `gathered` is compiled once.
    for (var k = 0u; k <= rays + 2u; k++) {
        let i = k - 1u;
        var number = frame * rays + i;
        if (k == 0u) {
            if (aimed.weight == 0.0) {
                continue;
            }
        } else if (i == rays) {
            if (p.brought[turn] <= 1e-6) {
                break;
            }
            number = p.watched[turn];
        } else if (i > rays) {
            if (seen.share == 0.0 || bitcast<f32>(p.dimmer.y) <= 1e-6) {
                break;
            }
            number = p.dimmer.x;
        }
        let at = sequence(seed, number);
        let d = select(direction(at, tb, p.normal), aimed.d, k == 0u);
        let found = gathered(id.x, origin, d, at, select(ANY, aimed.slot, k == 0u));
        if (k == 0u) {
            add(&light, found.light, sh1_light(d) * aimed.weight);
            glowed = brought(found.light, d, p.normal) * aimed.weight;
            continue;
        }
        let c = found.light;
        let own = brought(c, d, p.normal);
        if (i == rays) {
            seen = change(&p, turn, own);
            continue;
        }
        if (i > rays) {
            seen = change_rest(&p, seen, rest, own);
            break;
        }
        let quarter = at.x >> 30u;
        if (own > max(p.brought[quarter], brighter)) {
            turn = quarter;
            brighter = own;
            brightest = number;
        }
        if (own > p.brought[quarter] * LIKE) {
            carried[quarter] += own / f32(rays);
        } else {
            dim += own;
            if (chance(at, 0u) * dim < own) {
                dimmer = vec2<u32>(number, bitcast<u32>(own));
            }
        }
        let basis = sh1_light(d) / f32(rays);
        add(&light, c, basis);
        add(&bounce, found.bounce.light, basis);
        add(&moved, found.bounce.moved, basis);
    }
    if (brighter > p.brought[turn]) {
        if (p.brought[turn] < brighter * LIKE) {
            p.carried[turn] = 0.0;
            carried[turn] = brighter / f32(rays);
        }
        p.watched[turn] = brightest;
        p.brought[turn] = brighter;
    }
    let due = dim > chance(vec2<u32>(frame) ^ seed, 1u) * rest * REFRESH * f32(rays);
    if (dim > 0.0 && (due || bitcast<f32>(p.dimmer.y) <= 1e-6)) {
        p.dimmer = dimmer;
    }
    seen = change_glows(&p, seen, aimed.all);
    let gone = seen.size / max(max(shown, shown + seen.by), 1e-6);
    let was = offered(p, p.normal);
    keep_bounce(&p, bounce, moved);
    keep(id.x, p, light, carried, glowed, min(seen.share, gone), was);
}
