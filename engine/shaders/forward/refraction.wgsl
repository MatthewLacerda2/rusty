#define_import_path forward::refraction

#import common::{fog_factor, sky_fog}
#import fog::volumetric::{through_volume, volumetric_sky}
#import forward::bindings::{camera, material, s_linear_clamp, s_opaque, t_fog_volume, t_opaque}
#import forward::reflection::environment_reflection
#import lighting::ssr_march

const SPHERE: u32 = 3u;
// The ray mostly leaves the viewer, so its steps grow: 5 cm behind the glass, a seventh of the
// way gone further on. Hits are whole to 70 m, and fade out by 270 m.
const SPHERE_STEPS: i32 = 48;
const SPHERE_STEP: f32 = 0.05;
const SPHERE_GROWTH: f32 = 1.15;

// A `Sphere` surface's share of what is behind it. Marched once, after the shading, and only in
// the entries a translucent draws with: the rest leave the march out of their code.
struct Bent {
    world: vec3<f32>,
    normal: vec3<f32>,
    probes: u32,
    share: f32,
};
var<private> bent: Bent;

fn seen() -> vec3<f32> {
    if (bent.share <= 0.0) {
        return vec3<f32>(0.0);
    }
    return bent.share * through_sphere(bent.world, bent.normal, bent.probes);
}

// HDRP's `RefractionModelSphere`: the glass is a sphere `thickness` across that touches the
// surface here, and bends the ray going in and again coming out. `probes` packs the instance's
// reflection probes, which a ray the screen has no answer for reads.
fn through_sphere(world: vec3<f32>, N: vec3<f32>, probes: u32) -> vec3<f32> {
    let m = material();
    let V = normalize(camera.camera_pos - world);
    let Nf = faceForward(N, -V, N);
    let inward = refract(-V, Nf, 1.0 / m.ior);
    let cosine = -dot(Nf, inward);
    let inside = cosine * m.thickness;
    let out_normal = -Nf - 2.0 * cosine * inward;
    // `refract` out of the sphere, where the ray leaves at the angle it came in by: no
    // rounding at the rim can turn it into a total reflection.
    let R = normalize(m.ior * inward + (m.ior * cosine - dot(Nf, V)) * out_normal);
    let origin = world + inward * inside;
    let f = ssr_march::Frame(camera.view_proj, camera.camera_pos, vec3<f32>(0.0), vec4<f32>(0.0, 0.0, 0.0, 1.0));
    let hit = ssr_march::trace_growing(f, t_opaque, t_opaque, s_opaque, origin, R, SPHERE_STEPS, SPHERE_STEP, 0.0, 1.0, SPHERE_GROWTH).colour;
    var colour = hit.rgb;
    if (hit.w < 1.0) {
        colour = mix(beyond(world, origin, R, probes), hit.rgb, hit.w);
    }
    return colour * exp(-m.absorption.rgb * inside);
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
