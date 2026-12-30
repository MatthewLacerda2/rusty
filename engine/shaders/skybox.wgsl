#import depth
#import common::{AmbientLight, CameraUniforms, ProceduralSky, VertexInput, sky_fog}
#import sky::air::through_air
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

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) view_dir: vec3<f32>,
    // The clip-space position again, for the volumetric fog's screen lookup.
    @location(1) clip: vec4<f32>,
};

@vertex
fn vs_main(model: VertexInput) -> VertexOutput {
    var out: VertexOutput;
    out.view_dir = model.position;
    
    // We translate the skybox box around the camera position in world space
    let world_pos = model.position + camera.camera_pos;
    out.clip_position = camera.view_proj * vec4<f32>(world_pos, 1.0);
    
    // On the far plane, so it only fills pixels no geometry has drawn over.
    out.clip_position = depth::on_far_plane(out.clip_position);
    out.clip = out.clip_position;
    return out;
}

@group(1) @binding(0)
var t_skybox: texture_2d<f32>;
@group(1) @binding(1)
var s_skybox: sampler;

@fragment
fn fs_main(in: VertexOutput) -> SkyTargets {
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
