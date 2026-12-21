// `LightmapDensity`: each mesh's checker laid over its lightmap UVs at the texel size the next bake
// would give it, so a density reads before a bake is spent. Green is a normal size, blue a mesh
// the bake would size up to its minimum, red one the packer held at the page's cap (texels lost),
// and flat grey one that gets no lightmap (`ViewInputs::density`).
#define_import_path forward::view_modes::lightmap_density

#import forward::view_inputs::{ViewInputs, data, tint_by_facing}

// The packer's smallest edge (`rusty_lighting::lightmap::MIN_RESOLUTION`).
const MIN_EDGE: f32 = 4.0;

// sRGB bytes / 255.
fn grey() -> vec3<f32> {
    return data(vec3<f32>(128.0, 128.0, 128.0) / 255.0);
}

fn color(v: ViewInputs) -> vec3<f32> {
    let edge = v.density.z;
    if (edge <= 0.0) {
        return grey();
    }
    var tint = vec3<f32>(70.0, 200.0, 70.0) / 255.0;
    if (v.density.w > 0.5) {
        tint = vec3<f32>(230.0, 70.0, 70.0) / 255.0;
    } else if (edge <= MIN_EDGE) {
        tint = vec3<f32>(70.0, 110.0, 240.0) / 255.0;
    }
    // One texel per cell, alternating between full and 60% brightness; not antialiased.
    let cell = floor(v.density.xy * edge);
    let check = f32((i32(cell.x) + i32(cell.y)) & 1);
    return tint_by_facing(tint * mix(0.6, 1.0, check), v);
}
