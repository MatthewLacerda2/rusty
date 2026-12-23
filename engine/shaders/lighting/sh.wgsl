// The real L2 spherical-harmonic basis lives here, in `scene::Sh9`'s order and constants. Every
// shader that evaluates SH imports this one copy, so none can disagree.

#define_import_path lighting::sh

// The nine basis functions at unit direction `n`.
fn sh_basis(n: vec3<f32>) -> array<f32, 9> {
    var b: array<f32, 9>;
    b[0] = 0.2820948;
    b[1] = -0.4886025 * n.y;
    b[2] = 0.4886025 * n.z;
    b[3] = -0.4886025 * n.x;
    b[4] = 1.0925484 * n.x * n.y;
    b[5] = -1.0925484 * n.y * n.z;
    b[6] = 0.31539157 * (3.0 * n.z * n.z - 1.0);
    b[7] = -1.0925484 * n.x * n.z;
    b[8] = 0.5462742 * (n.x * n.x - n.y * n.y);
    return b;
}

// An L1 light kept as irradiance over pi, ready to read: x the constant band, yzw the linear
// one. What radiance 1 along unit `d` adds as one of a uniform hemisphere's samples: weight 2 pi,
// the bands' cosine kernels pi and 2 pi / 3 over the basis' squared constants, over pi.
fn sh1_light(d: vec3<f32>) -> vec4<f32> {
    return vec4<f32>(0.5, d);
}

// A channel each. The same radiance over the whole hemisphere around `n` reads as itself.
fn sh1_irradiance(light: array<vec4<f32>, 3>, n: vec3<f32>) -> vec3<f32> {
    let at = vec4<f32>(1.0, n);
    return max(vec3<f32>(dot(light[0], at), dot(light[1], at), dot(light[2], at)), vec3<f32>(0.0));
}
