// One sky of a fade (`render::ibl::sky_cube::fade`), panorama or procedural. The skies are drawn
// one over the other, each mixed in by the blend constant. Fog and air are affine in the colour
// and the weights sum to 1, so mixing after them is mixing the skies.
#import common::{CameraUniforms, ProceduralSky, VertexInput, procedural_sky, sky_fog}
#import sky::air::through_air
#import sky::box::{SkyVertex, sky_vertex}
#import sky::motion::{SkyTargets, sky_targets}
#import sky::panorama::{panorama_light, panorama_uv}

@group(0) @binding(0)
var<uniform> camera: CameraUniforms;

@group(1) @binding(0)
var t_sky: texture_2d<f32>;
@group(1) @binding(1)
var s_sky: sampler;

// `render::ibl::sky_cube::fade::SkyUniform`: change both together.
struct Sky {
    // rgb the procedural sky's ambient colour, w 1 for a panorama.
    tint: vec4<f32>,
    procedural: ProceduralSky,
    panorama: vec4<f32>,
};
@group(2) @binding(0)
var<uniform> sky: Sky;

@vertex
fn vs_main(model: VertexInput) -> SkyVertex {
    return sky_vertex(camera, model.position);
}

@fragment
fn fs_main(in: SkyVertex) -> SkyTargets {
    let dir = normalize(in.view_dir);
    var light: vec3<f32>;
    var alpha = 1.0;
    if (sky.tint.w > 0.5) {
        // Level 0, as `skybox.wgsl` says.
        let texel = textureSampleLevel(t_sky, s_sky, panorama_uv(sky.panorama, dir), 0.0);
        light = panorama_light(sky.panorama, texel.rgb);
        alpha = texel.a;
    } else {
        light = procedural_sky(sky.procedural, sky.tint.rgb, dir);
    }
    let fogged = sky_fog(camera.fog, light, dir, camera.camera_pos);
    let color = vec4<f32>(through_air(fogged, camera.volumetric, in.clip), alpha);
    return sky_targets(camera, color, dir);
}
