// A fade's reflection cube: its skies' prefiltered cubes (`sky/prefilter.wgsl`) mixed, one level a
// dispatch, so no frame of a fade captures a sky again. A procedural cube's two terms are joined by
// its ambient colour, so the result is read as a panorama's.

struct Params {
    weights: vec4<f32>,
    // rgb a procedural sky's ambient colour, w 1 for a panorama.
    tints: array<vec4<f32>, 4>,
};

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var t_first: texture_2d_array<f32>;
@group(0) @binding(2) var t_second: texture_2d_array<f32>;
@group(0) @binding(3) var t_third: texture_2d_array<f32>;
@group(0) @binding(4) var t_fourth: texture_2d_array<f32>;
@group(0) @binding(5) var out_face: texture_storage_2d_array<rgba16float, write>;

fn weighed(i: u32, texel: vec4<f32>) -> vec3<f32> {
    let tint = params.tints[i];
    let light = select(texel.rgb + texel.a * tint.rgb, texel.rgb, tint.w > 0.5);
    return light * params.weights[i];
}

@compute @workgroup_size(8, 8, 1)
fn cs_blend(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = textureDimensions(out_face);
    if (id.x >= size.x || id.y >= size.y) {
        return;
    }
    let light = weighed(0u, textureLoad(t_first, id.xy, id.z, 0))
        + weighed(1u, textureLoad(t_second, id.xy, id.z, 0))
        + weighed(2u, textureLoad(t_third, id.xy, id.z, 0))
        + weighed(3u, textureLoad(t_fourth, id.xy, id.z, 0));
    textureStore(out_face, id.xy, id.z, vec4<f32>(min(light, vec3<f32>(65504.0)), 1.0));
}
