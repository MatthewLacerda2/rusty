#define_import_path forward::refraction

#import common::{fog_factor, sky_fog}
#import fog::volumetric::{through_volume, volumetric_sky}
#import forward::bindings::{camera, material, s_linear_clamp, s_opaque, t_fog_volume, t_opaque}
#import forward::reflection::environment_reflection
#import forward::ssr_rays::{refracted_ray, Traced}
#import lighting::bend
#import lighting::ssr_march

// The ray mostly leaves the viewer, so its steps grow: 5 cm behind the glass, a seventh of the
// way gone further on. Hits are whole to 70 m, and fade out by 270 m.
const STEPS: i32 = 48;
const STEP: f32 = 0.05;
const GROWTH: f32 = 1.15;

// A marching surface's share of what is behind it. Marched once, after the shading, and only in
// the entries a translucent draws with: the rest leave the march out of their code.
struct Bent {
    world: vec3<f32>,
    normal: vec3<f32>,
    pixel: vec2<f32>,
    probes: u32,
    share: f32,
};
var<private> bent: Bent;

fn marches(model: u32) -> bool {
    return model >= bend::SPHERE;
}

fn seen() -> vec3<f32> {
    if (bent.share <= 0.0) {
        return vec3<f32>(0.0);
    }
    return bent.share * through_glass(bent.world, bent.normal, bent.pixel, bent.probes);
}

// The screen first, then the traced ray where the march is not sure, then what is beyond.
// `probes` packs the instance's reflection probes.
fn through_glass(world: vec3<f32>, N: vec3<f32>, pixel: vec2<f32>, probes: u32) -> vec3<f32> {
    let m = material();
    let V = normalize(camera.camera_pos - world);
    let out = bend::through(m.refraction_model, m.ior, m.thickness, world, V, N);
    var steps = STEPS;
    var growth = GROWTH;
    var ray = Traced(vec4<f32>(0.0), false);
    if (m.refraction_model >= bend::TRACED) {
        steps = i32(camera.view.z);
        growth = bitcast<f32>(camera.view.w);
        ray = refracted_ray(world, N, pixel);
    }
    let f = ssr_march::Frame(camera.view_proj, camera.camera_pos, vec3<f32>(0.0), vec4<f32>(0.0, 0.0, 0.0, 1.0));
    // What stands nearer than the glass is thick is met before the ray leaves it.
    let near = ssr_march::within(f, t_opaque, s_opaque, world, out.at);
    var hit = ssr_march::Hit(near.colour, 0.0);
    var inside = near.dist;
    if (near.state == ssr_march::FRONT || (near.state == ssr_march::BEYOND && !ray.known)) {
        hit = ssr_march::trace_growing(f, t_opaque, t_opaque, s_opaque, out.at, out.dir, steps, STEP, 0.0, 1.0, growth, ray.known);
        inside = out.inside;
    }
    var colour = hit.colour.rgb * hit.colour.a * bend::absorbed(m.refraction_model, m.absorption.rgb, inside, hit.dist);
    var rest = 1.0 - hit.colour.a;
    // Absorbed where it was traced.
    colour += ray.light.rgb * ray.light.a * rest;
    rest *= 1.0 - ray.light.a;
    if (rest > 0.0) {
        colour += rest * beyond(world, out.at, out.dir, probes) * bend::absorbed(m.refraction_model, m.absorption.rgb, out.inside, 0.0);
    }
    return colour;
}

// What a ray that meets nothing shows: where it points on screen, what is drawn there behind
// everything (the sky, a `SolidColor` background, the cameras under an overlay), else the
// reflection probes or the sky. Under the air before the glass, and the sky's own.
fn beyond(world: vec3<f32>, origin: vec3<f32>, R: vec3<f32>, probes: u32) -> vec3<f32> {
    let clip = camera.view_proj * vec4<f32>(R, 0.0);
    let s = clip.xy / max(clip.w, 1e-6);
    let uv = vec2<f32>(s.x * 0.5 + 0.5, 0.5 - s.y * 0.5);
    var k = 0.0;
    var drawn = vec4<f32>(0.0);
    if (clip.w > 0.0 && all(uv > vec2<f32>(0.0)) && all(uv < vec2<f32>(1.0))) {
        drawn = ssr_march::texel(t_opaque, uv);
        let edge = min(min(uv.x, 1.0 - uv.x), min(uv.y, 1.0 - uv.y));
        k = select(0.0, min(edge / ssr_march::SCREEN_FADE, 1.0), drawn.a >= ssr_march::SKY_DEPTH);
    }
    let before = fog_factor(camera.fog, world, camera.camera_pos);
    // The sky's own share of the fog.
    var white = camera.fog;
    white.color = vec3<f32>(1.0);
    let along = sky_fog(white, vec3<f32>(0.0), R, camera.camera_pos).x;
    let share = max(before, along);
    var colour = vec3<f32>(0.0);
    if (k < 1.0) {
        let far = mix(environment_reflection(origin, R, R, 0.0, probes, vec2<f32>(0.0)), camera.fog.color, share);
        colour = through_volume(far, volumetric_sky(t_fog_volume, s_linear_clamp, camera.volumetric, clip));
    }
    // Drawn with `along` of it already.
    let more = (share - along) / max(1.0 - along, 1e-4);
    return mix(colour, mix(drawn.rgb, camera.fog.color, more), k);
}
