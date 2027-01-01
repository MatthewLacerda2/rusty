// How a refracting surface bends a ray: HDRP's refraction models. The forward pass and the traced
// ray both read it, so the two leave the glass alike.

#define_import_path lighting::bend

// `RefractionModel`'s, with `TRACED` beside it under *ray-traced refraction*.
const SPHERE: u32 = 3u;
const MODEL: u32 = 3u;
const TRACED: u32 = 4u;

struct Exit {
    at: vec3<f32>,
    dir: vec3<f32>,
    // The way through the glass, and its metres.
    inward: vec3<f32>,
    inside: f32,
};

// `V` toward the eye.
fn through(model: u32, ior: f32, thickness: f32, world: vec3<f32>, V: vec3<f32>, N: vec3<f32>) -> Exit {
    let Nf = faceForward(N, -V, N);
    let inward = refract(-V, Nf, 1.0 / ior);
    let cosine = -dot(Nf, inward);
    if ((model & MODEL) != SPHERE) {
        // `RefractionModelBox`: the ray leaves a slab parallel to the way it came.
        let inside = thickness / max(cosine, 1e-5);
        return Exit(world + inward * inside, -V, inward, inside);
    }
    // `RefractionModelSphere`: a sphere `thickness` across that touches the surface here, and
    // bends the ray going in and again coming out.
    let inside = cosine * thickness;
    let out_normal = -Nf - 2.0 * cosine * inward;
    // `refract` out of the sphere, where the ray leaves at the angle it came in by: no
    // rounding at the rim can turn it into a total reflection.
    let R = normalize(ior * inward + (ior * cosine - dot(Nf, V)) * out_normal);
    return Exit(world + inward * inside, R, inward, inside);
}

// What the glass leaves of light from `dist` past it, `inside` gone in it: a slab absorbs over the
// way to what is behind, as `Planar` does unmarched, a sphere over the glass alone.
fn absorbed(model: u32, absorption: vec3<f32>, inside: f32, dist: f32) -> vec3<f32> {
    let way = select(inside + dist, inside, (model & MODEL) == SPHERE);
    return exp(-absorption * way);
}
