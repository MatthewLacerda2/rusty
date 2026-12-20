// `MipLevel`'s level: the mip the base colour map is read at, as `Trilinear` picks it.
#define_import_path forward::mip_level

#import forward::bindings::{camera, material}
#import forward::mapping::{MapCoords, TRIPLANAR}

// `TRILINEAR_ANISOTROPY`: the level follows the shorter axis, held to the longer over
// this many taps.
const ANISO_CLAMP: f32 = 16.0;

fn aniso_level(size: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> f32 {
    let a = length(dx * size);
    let b = length(dy * size);
    let longer = max(a, b);
    let shorter = min(a, b);
    return log2(max(max(shorter, longer / ANISO_CLAMP), 1e-12));
}

// Held to the map's last resident mip, as the sampler is. No TAA bias: a debug view has no TAA.
// Triplanar shows its heaviest projection. Takes derivatives: call it in uniform control flow.
fn mip_level(t: texture_2d<f32>, c: MapCoords) -> f32 {
    let size = vec2<f32>(textureDimensions(t));
    var level = aniso_level(size, c.dx, c.dy);
    if (material().uv_mapping == TRIPLANAR) {
        let x = aniso_level(size, dpdx(c.x), dpdy(c.x));
        let y = aniso_level(size, dpdx(c.y), dpdy(c.y));
        let z = aniso_level(size, dpdx(c.z), dpdy(c.z));
        let heavy = max(c.weights.x, max(c.weights.y, c.weights.z));
        level = select(select(z, y, c.weights.y == heavy), x, c.weights.x == heavy);
    }
    return min(level, f32(textureNumLevels(t) - 1u));
}
