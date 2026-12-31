#import common::{AmbientLight, CameraUniforms, ProceduralSky, VertexInput, sky_fog}
#import sky::air::through_air
#import sky::box::{SkyVertex, sky_vertex}
#import sky::motion::{SkyTargets, sky_targets}
#import sky::panorama::{panorama_light, panorama_uv}

@group(0) @binding(0)
var<uniform> camera: CameraUniforms;

// A prefix of the forward pass's `LightingUniforms`, as `sky_gradient.wgsl`'s.
struct SkyLighting {
    ambient: AmbientLight,
    sky: ProceduralSky,
    panorama: vec4<f32>,
};
@group(0) @binding(1)
var<uniform> lighting: SkyLighting;

@vertex
fn vs_main(model: VertexInput) -> SkyVertex {
    return sky_vertex(camera, model.position);
}

@group(1) @binding(0)
var t_skybox: texture_2d<f32>;
@group(1) @binding(1)
var s_skybox: sampler;

@fragment
fn fs_main(in: SkyVertex) -> SkyTargets {
    let dir = normalize(in.view_dir);
    // Level 0: the panorama shares its cached upload, mips and all, with any
    // material using the file, and `panorama_uv`'s atan2 seam would make the
    // derivatives pick a coarse mip, a flat line down the sky.
    let sky = textureSampleLevel(t_skybox, s_skybox, panorama_uv(lighting.panorama, dir), 0.0);
    let light = panorama_light(lighting.panorama, sky.rgb);
    // Blend toward the scene fog at the horizon so fogged geometry doesn't
    // silhouette against a clear sky.
    // Then the volumetric fog's whole depth.
    let fogged = sky_fog(camera.fog, light, dir, camera.camera_pos);
    let color = vec4<f32>(through_air(fogged, camera.volumetric, in.clip), sky.a);
    return sky_targets(camera, color, dir);
}
