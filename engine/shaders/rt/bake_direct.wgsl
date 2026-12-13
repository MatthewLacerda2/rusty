// A lightmap bake's direct half on the GPU (`render::rays::bake::tracer`): per texel, its
// validity, its lights' direct light and direction, and its shadowmask. The CPU's twin is
// `lighting::lightmap::trace` (`valid`, `shown`, `direct`, `mask`), held equal within noise
// by `rays::bake::tracer`'s tests. One invocation owns one texel: no atomics.

#import rt::bake::{bake_closest, bake_face_of, BAKE_NONE}
#import rt::bake_rng::{bake_seed, bake_draw}
#import rt::bake_light::{BakeLamp, lamp_arrival, lamp_reaches, LAMP_AREA, LAMP_BAKES_DIRECT, LAMP_NO_MASK, LAMP_FAR}
#import rt::bake_area::{area, own_lamp, occluded, pair_add, Pair, NONE_LIT, BAKE_T_MIN}

// `trace::SURFACE_OFFSET`, world units.
const SURFACE_OFFSET: f32 = 1e-3;
const PI: f32 = 3.14159265358979;
const TAU: f32 = 6.28318530717959;
// `trace::validity::PROBES`.
const VALIDITY_PROBES: u32 = 32u;
// `DirectParams::flags`.
const HALF_LAMBERT: u32 = 1u;
const AREA_PROBE: u32 = 2u;

// Mirrors `tracer::packing::Params`. `strata` is `area::strata(direct samples)`;
// `tolerance` is `BakeSettings::backface_tolerance_of`'s.
struct DirectParams {
    probes_seed: vec2<u32>,
    direct_seed: vec2<u32>,
    lamps: u32,
    strata: u32,
    tolerance: f32,
    flags: u32,
    count: u32,
    pad_a: u32,
    pad_b: u32,
    pad_c: u32,
};

struct Texel {
    position: vec3<f32>,
    mesh: u32,
    normal: vec3<f32>,
    index: u32,
};

// `TexelLight`'s direct half; `valid` 0 is `TexelLight::INSIDE`.
struct Lit {
    direct: vec3<f32>,
    valid: u32,
    dir: vec3<f32>,
    pad: u32,
    mask: vec4<f32>,
};

@group(0) @binding(0) var<uniform> params: DirectParams;
@group(0) @binding(1) var<storage, read> texels: array<Texel>;
@group(0) @binding(2) var<storage, read> lamps: array<BakeLamp>;
@group(0) @binding(3) var<storage, read_write> lit: array<Lit>;

fn half_lambert() -> bool {
    return (params.flags & HALF_LAMBERT) != 0u;
}

// `glam::Vec3::any_orthonormal_pair`'s first, second in `b`: `signum` keeps -0's sign.
fn cosine_sample(n: vec3<f32>) -> vec3<f32> {
    let u1 = bake_draw();
    let u2 = bake_draw();
    let r = sqrt(u1);
    let phi = TAU * u2;
    let local = vec3<f32>(r * cos(phi), r * sin(phi), sqrt(max(1.0 - u1, 0.0)));
    let sign = select(1.0, -1.0, (bitcast<u32>(n.z) & 0x80000000u) != 0u);
    let a = -1.0 / (sign + n.z);
    let b = n.x * n.y * a;
    let t = vec3<f32>(1.0 + sign * n.x * n.x * a, sign * b, -sign * n.x);
    let s = vec3<f32>(b, sign + n.y * n.y * a, -n.y);
    return normalize(t * local.x + s * local.y + n * local.z);
}

// `Tracer::valid`: few enough probe rays see a back face.
fn valid(position: vec3<f32>, normal: vec3<f32>) -> bool {
    if params.tolerance <= 0.0 {
        return true;
    }
    let origin = position + normal * SURFACE_OFFSET;
    var back = 0u;
    for (var i = 0u; i < VALIDITY_PROBES; i++) {
        let dir = cosine_sample(normal);
        let hit = bake_closest(origin, dir, BAKE_T_MIN, LAMP_FAR);
        if hit.at != BAKE_NONE && dot(bake_face_of(hit), dir) >= 0.0 {
            back += 1u;
        }
    }
    let probes = f32(VALIDITY_PROBES);
    return probes - f32(back) >= params.tolerance * probes;
}

// `Tracer::direct`: every light baking direct light.
fn direct(point: vec3<f32>, normal: vec3<f32>) -> Pair {
    var sum = NONE_LIT;
    let probe = (params.flags & AREA_PROBE) != 0u;
    for (var i = 0u; i < params.lamps; i++) {
        let lamp = lamps[i];
        if (lamp.flags & LAMP_BAKES_DIRECT) == 0u {
            continue;
        }
        if lamp.kind == LAMP_AREA {
            if lamp_reaches(lamp, point) {
                sum = pair_add(sum, area(lamp, point, normal, params.strata, half_lambert(), probe));
            }
        } else {
            sum = pair_add(sum, own_lamp(lamp, point, normal, vec2<f32>(0.0), 1.0, half_lambert()));
        }
    }
    return sum;
}

// `Tracer::mask`: each masked light's visibility from the point.
fn mask(point: vec3<f32>) -> vec4<f32> {
    var out = vec4<f32>(1.0);
    for (var i = 0u; i < params.lamps; i++) {
        let lamp = lamps[i];
        if lamp.mask == LAMP_NO_MASK {
            continue;
        }
        let a = lamp_arrival(lamp, point, vec2<f32>(0.0));
        if a.ok && occluded(point, a) {
            out[lamp.mask] = 0.0;
        }
    }
    return out;
}

@compute @workgroup_size(64)
fn cs_direct(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if i >= params.count {
        return;
    }
    let t = texels[i];
    bake_seed(params.probes_seed, t.mesh, t.index);
    if !valid(t.position, t.normal) {
        lit[i] = Lit(vec3<f32>(0.0), 0u, vec3<f32>(0.0), 0u, vec4<f32>(1.0));
        return;
    }
    bake_seed(params.direct_seed, t.mesh, t.index);
    let origin = t.position + t.normal * SURFACE_OFFSET;
    let d = direct(origin, t.normal);
    lit[i] = Lit(d.e / PI, 1u, d.dir / PI, 0u, mask(origin));
}
