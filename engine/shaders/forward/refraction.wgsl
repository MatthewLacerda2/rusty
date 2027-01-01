#define_import_path forward::refraction

#import forward::bindings::{camera, material, s_opaque, t_opaque}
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
        colour = mix(environment_reflection(origin, R, R, 0.0, probes, vec2<f32>(0.0)), hit.rgb, hit.w);
    }
    return colour * exp(-m.absorption.rgb * inside);
}
