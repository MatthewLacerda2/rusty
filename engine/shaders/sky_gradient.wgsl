// The procedural sky, drawn when no panorama is bound. A colour its settings leave unset
// follows `ambient.color`, whatever the ambient mode: a `Gradient` ambient lights surfaces
// only and never tints the sky, as Unity's skybox.
#import common::{AmbientLight, CameraUniforms, ProceduralSky, VertexInput, procedural_sky, sky_fog}
#import sky::air::through_air
#import sky::box::{SkyVertex, sky_vertex}
#import sky::motion::{SkyTargets, sky_targets}

@group(0) @binding(0)
var<uniform> camera: CameraUniforms;

// A prefix of the forward pass's `LightingUniforms`: we only need the leading `ambient` term
// and the procedural sky's settings, and a uniform binding may declare a struct smaller than
// the bound buffer.
struct SkyLighting {
    ambient: AmbientLight,
    sky: ProceduralSky,
};
@group(0) @binding(1)
var<uniform> lighting: SkyLighting;

@vertex
fn vs_main(model: VertexInput) -> SkyVertex {
    return sky_vertex(camera, model.position);
}

@fragment
fn fs_main(in: SkyVertex) -> SkyTargets {
    let dir = normalize(in.view_dir);
    let color = procedural_sky(lighting.sky, lighting.ambient.color, dir);

    let hazed = sky_fog(camera.fog, color, dir, camera.camera_pos);
    let fogged = vec4<f32>(through_air(hazed, camera.volumetric, in.clip), 1.0);
    return sky_targets(camera, fogged, dir);
}
