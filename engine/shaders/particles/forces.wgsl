// `ForceField::acceleration` and its curl noise (`components::particle::forces`), step for step:
// change them together.
#define_import_path particles::forces

// `ForceField` as the record's `GpuForces` holds it.
struct GpuForces {
    to_sim: mat4x4<f32>,
    from_sim: mat4x4<f32>,
    // Strength, frequency, scroll speed, octaves.
    noise: vec4<f32>,
    // xyz: force over life; w: 1 when any force is on.
    force: vec4<f32>,
    // xyz: vortex axis; w: strength.
    axis: vec4<f32>,
    // xyz: vortex center; w: pull.
    center: vec4<f32>,
    // xyz: attraction point; w: strength.
    attract: vec4<f32>,
    // x: attraction radius.
    reach: vec4<f32>,
};

const ON_AXIS: f32 = 1e-6;
const NOISE_MAX_COORD: f32 = 1e9;

// Three independent values in [-1, 1] for a lattice corner (PCG3D).
fn corner(cell: vec3<i32>) -> vec3<f32> {
    var v = bitcast<vec3<u32>>(cell) * 1664525u + vec3<u32>(1013904223u);
    v.x = v.x + v.y * v.z;
    v.y = v.y + v.z * v.x;
    v.z = v.z + v.x * v.y;
    v = v ^ (v >> vec3<u32>(16u));
    v.x = v.x + v.y * v.z;
    v.y = v.y + v.z * v.x;
    v.z = v.z + v.x * v.y;
    return vec3<f32>(v >> vec3<u32>(8u)) * (2.0 / 16777215.0) - vec3<f32>(1.0);
}

// The curl of the three-component value-noise potential at `q`.
fn curl_at(q: vec3<f32>) -> vec3<f32> {
    let low = floor(q);
    let f = q - low;
    let cell = vec3<i32>(low);
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let du = f * f * 30.0 * (f * (f - 2.0) + 1.0);
    var dx = vec3<f32>(0.0);
    var dy = vec3<f32>(0.0);
    var dz = vec3<f32>(0.0);
    for (var i = 0; i < 8; i = i + 1) {
        let at = vec3<i32>(i & 1, (i >> 1u) & 1, (i >> 2u) & 1);
        let value = corner(cell + at);
        let near = at == vec3<i32>(0);
        let w = select(u, vec3<f32>(1.0) - u, near);
        let dw = select(du, -du, near);
        dx = dx + value * (dw.x * w.y * w.z);
        dy = dy + value * (w.x * dw.y * w.z);
        dz = dz + value * (w.x * w.y * dw.z);
    }
    return vec3<f32>(dy.z - dz.y, dz.x - dx.z, dx.y - dy.x);
}

fn curl(q: vec3<f32>, octaves: u32) -> vec3<f32> {
    var sum = vec3<f32>(0.0);
    var scale = 1.0;
    var weight = 1.0;
    for (var o = 0u; o < octaves; o = o + 1u) {
        let at = q * scale;
        // False for a NaN too.
        if (all(abs(at) < vec3<f32>(NOISE_MAX_COORD))) {
            sum = sum + curl_at(at) * weight;
        }
        scale = scale * 2.0;
        weight = weight * 0.5;
    }
    return sum;
}

// `ForceField::acceleration`.
fn force_at(f: GpuForces, position: vec3<f32>, scale: f32, time: f32) -> vec3<f32> {
    var a = f.force.xyz * scale;
    let octaves = u32(f.noise.w);
    if (octaves > 0u) {
        let at = (f.to_sim * vec4<f32>(position, 1.0)).xyz;
        let q = at * f.noise.y + vec3<f32>(time * f.noise.z);
        let swirl = curl(q, octaves) * f.noise.x;
        a = a + (f.from_sim * vec4<f32>(swirl, 0.0)).xyz;
    }
    let axis = f.axis.xyz;
    let from_center = position - f.center.xyz;
    let radial = from_center - axis * dot(from_center, axis);
    let out_by = length(radial);
    if (any(axis != vec3<f32>(0.0)) && out_by > ON_AXIS) {
        let outward = radial / out_by;
        a = a + cross(axis, outward) * f.axis.w - outward * f.center.w;
    }
    let to_point = f.attract.xyz - position;
    let distance_to = length(to_point);
    let radius = f.reach.x;
    if (f.attract.w != 0.0 && distance_to > ON_AXIS && distance_to < radius) {
        a = a + to_point / distance_to * (f.attract.w * (1.0 - distance_to / radius));
    }
    return a;
}
