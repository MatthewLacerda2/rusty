// A lightmap bake's indirect half on the GPU (`render::rays::bake::tracer`): per texel, a
// pass's share of its cosine-sampled paths, with next-event estimation at every hit, the sky
// where a path escapes, emissive surfaces where it lands on one, Russian roulette and the
// indirect clamp. The CPU's twin is `lighting::lightmap::trace` (`gather`, `Tracer::path`),
// held equal within noise by `rays::bake::tracer`'s tests. One invocation owns one texel: no
// atomics. Each texel's stream and sums stay with the tracer between passes, so a texel
// draws the stream a CPU bake draws for it, `Rng::new(seed, mesh, texel)`.

#import rt::bake::{bake_albedo_of, bake_closest, bake_face_of, bake_normal_of, bake_point_of, bake_run_of, bake_tris, BAKE_NONE, BAKE_SURFACE_OFFSET, BAKE_PI, BakeHit}
#import rt::bake_rng::{bake_seed, bake_resume, bake_kept, bake_draw, bake_cosine}
#import rt::bake_light::{bake_luminance, LAMP_FAR}
#import rt::bake_area::{Pair, BAKE_T_MIN}
#import rt::bake_emit::{bake_sky, emitters, emitter_pdf}
#import rt::bake_nee::{next_event, emitter_chance, balance}

// `trace::INDIRECT_CLAMP` and `trace::ROULETTE`.
const INDIRECT_CLAMP: f32 = 10.0;
const ROULETTE_LOW: f32 = 0.05;
const ROULETTE_HIGH: f32 = 0.95;
const MIN_POSITIVE: f32 = 1.17549435e-38;

// Mirrors `tracer::packing::GatherParams`. `seed` is the bake's, seeding a fresh texel.
struct GatherParams {
    seed: vec2<u32>,
    bounces: u32,
    count: u32,
};

// Mirrors `tracer::packing::PathTexel`: the texel, this pass's `paths`, and what it carries
// between passes (its stream, unless `fresh`, and its sums).
struct PathTexel {
    position: vec3<f32>,
    mesh: u32,
    normal: vec3<f32>,
    index: u32,
    sum: vec3<f32>,
    paths: u32,
    dir: vec3<f32>,
    fresh: u32,
    rng: vec2<u32>,
    pad: vec2<u32>,
};

@group(0) @binding(0) var<uniform> params: GatherParams;
@group(0) @binding(1) var<storage, read_write> texels: array<PathTexel>;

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
    let k = bake_run_of(hit).emitter;
    if k == BAKE_NONE {
        return vec3<f32>(0.0);
    }
    let face = bake_face_of(hit);
    let len = length(face);
    let unit = select(vec3<f32>(0.0), face / len, len > 0.0 && len <= 3.40282347e38);
    let cos_emit = -dot(dir, unit);
    let chance = emitter_chance(k, last.point, last.normal, last.total, last.with_emitters);
    let light = chance * emitter_pdf(k, distance(bake_point_of(hit), last.point), cos_emit);
    return emitters[k].radiance * balance(dot(last.normal, dir) / BAKE_PI, light);
}

fn clamp_indirect(radiance: vec3<f32>) -> vec3<f32> {
    let peak = max(max(radiance.x, radiance.y), radiance.z);
    return select(radiance, radiance * (INDIRECT_CLAMP / peak), peak > INDIRECT_CLAMP);
}

// `Tracer::path`: one path's light and direction, the texel's own next event included.
fn path(start: vec3<f32>, start_normal: vec3<f32>) -> Pair {
    let bounces = max(params.bounces, 1u);
    let own = next_event(start, start_normal, false, true);
    var last = Last(start, start_normal, own.total, true);
    var radiance = vec3<f32>(0.0);
    var throughput = vec3<f32>(1.0);
    var first = vec3<f32>(0.0);
    var origin = start;
    var normal = start_normal;
    for (var depth = 0u; depth < bounces; depth++) {
        if depth >= 2u {
            let p = clamp(max(max(throughput.x, throughput.y), throughput.z), ROULETTE_LOW, ROULETTE_HIGH);
            if bake_draw() >= p {
                break;
            }
            throughput /= p;
        }
        let dir = bake_cosine(normal);
        if depth == 0u {
            first = dir;
        }
        let hit = bake_closest(origin, dir, BAKE_T_MIN, LAMP_FAR);
        if hit.at == BAKE_NONE {
            radiance += throughput * bake_sky(dir);
            break;
        }
        if dot(bake_face_of(hit), dir) >= 0.0 {
            break;
        }
        let hit_normal = bake_normal_of(hit);
        let point = bake_point_of(hit) + hit_normal * BAKE_SURFACE_OFFSET;
        let albedo = bake_albedo_of(hit);
        radiance += throughput * glow(hit, last, dir);
        let more = depth + 1u < bounces;
        let event = next_event(point, hit_normal, true, more);
        last = Last(point, hit_normal, event.total, more);
        radiance += throughput * albedo * event.lit.e / BAKE_PI;
        throughput *= albedo;
        origin = point;
        normal = hit_normal;
    }
    let total = own.lit.e / BAKE_PI + radiance;
    let clamped = clamp_indirect(total);
    let scale = bake_luminance(clamped) / max(bake_luminance(total), MIN_POSITIVE);
    let dir = (own.lit.dir / BAKE_PI + first * bake_luminance(radiance)) * min(scale, 1.0);
    return Pair(clamped, dir);
}

@compute @workgroup_size(64)
fn cs_gather(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if i >= params.count {
        return;
    }
    var t = texels[i];
    if t.fresh != 0u {
        bake_seed(params.seed, t.mesh, t.index);
    } else {
        bake_resume(t.rng);
    }
    let origin = t.position + t.normal * BAKE_SURFACE_OFFSET;
    for (var p = 0u; p < t.paths; p++) {
        let traced = path(origin, t.normal);
        t.sum += traced.e;
        t.dir += traced.dir;
    }
    t.rng = bake_kept();
    t.fresh = 0u;
    texels[i] = t;
}
