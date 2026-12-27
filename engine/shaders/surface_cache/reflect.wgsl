#define_import_path surface_cache::reflect

// A reflection's ray hit, lit by the cache (`CACHE_LIT`). It asks for no patch.

#import rt::shade::{baked_irradiance, hit_object, shaded, surface}
#import rt::trace::{Hit, hit_record}
#import surface_cache::cache::cache
#import surface_cache::fit::level
#import surface_cache::held::{before, held_in}
#import surface_cache::lamps::lamp_light
#import surface_cache::patch::{shown, trust}
#import surface_cache::rings::{cell_size, Key, OFF_SURFACE, ring_at, share_of, side_of, SIDES}

// `gather.wgsl`'s.
const COVERED: f32 = 8.0;

// rgb: E / pi, a: how far it is to be trusted. A mirror shows each cell's patch as a
// square, so the eight about `at` are blended.
fn patches_at(ring: u32, at: vec3<f32>, n: vec3<f32>) -> vec4<f32> {
    let cell = at / cell_size(ring) + n * OFF_SURFACE - 0.5;
    let base = floor(cell);
    let f = cell - base;
    var light = vec3<f32>(0.0);
    var weight = 0.0;
    var found = 0.0;
    var trusted = 0.0;
    for (var i = 0u; i < 8u; i++) {
        let o = vec3<u32>(i & 1u, (i >> 1u) & 1u, i >> 2u);
        let t = mix(1.0 - f, f, vec3<f32>(o));
        let key = Key(vec3<i32>(base) + vec3<i32>(o), ring * SIDES + side_of(n));
        let held = held_in(key, at, n);
        if (held.slot == 0u) {
            continue;
        }
        let p = before[held.slot - 1u];
        let w = held.share * t.x * t.y * t.z;
        let own = w * trust(p) * level(p, at, n);
        light += shown(p, n) * own;
        weight += own;
        found += w;
        trusted += w * trust(p);
    }
    return vec4<f32>(light / max(weight, 1e-9), saturate(found * COVERED) * trusted / max(found, 1e-6));
}

// Its ring's light fades into the next one's, but keeps what that lacks: a ray asks for a patch in
// one ring alone. The rest is `baked`.
fn kept_light(at: vec3<f32>, n: vec3<f32>, baked: vec3<f32>) -> vec3<f32> {
    let ring = ring_at(at);
    let near = patches_at(ring, at, n);
    var own = near.a * share_of(ring, at);
    var far = vec4<f32>(0.0);
    if (own < 1.0 && ring + 1u < cache.rings) {
        far = patches_at(ring + 1u, at, n);
        far.a *= 1.0 - own;
        own += min(near.a - own, 1.0 - own - far.a);
    }
    let light = near.rgb * own + far.rgb * far.a;
    return baked * (1.0 - own - far.a) + light * cache.screen.x;
}

// In place of `rt::shade::shade`.
fn shade(hit: Hit, origin: vec3<f32>, d: vec3<f32>, width: f32) -> vec3<f32> {
    let record = hit_record(hit);
    let s = surface(hit, record, origin, d, width);
    if (!s.lit) {
        return s.albedo;
    }
    let o = hit_object(hit);
    let baked = baked_irradiance(o, s.luv, s.n);
    let paged = o.lightmap_page > 0u;
    var light = baked;
    if (!paged) {
        light = kept_light(s.p - cache.origin.xyz, s.n, baked);
    }
    light += lamp_light(s.p, s.n, paged, vec2<u32>(0u), true);
    return shaded(hit, record, d, s, o, baked, light);
}
