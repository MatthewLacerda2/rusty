// The box every sky pass draws: `skybox.wgsl`, `sky_gradient.wgsl` and `sky/fade.wgsl`.

#define_import_path sky::box

#import depth
#import common::CameraUniforms

struct SkyVertex {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) view_dir: vec3<f32>,
    // The clip-space position again, for the volumetric fog's screen lookup.
    @location(1) clip: vec4<f32>,
};

// Around the camera, on the far plane, so it only fills pixels no geometry has drawn over.
fn sky_vertex(camera: CameraUniforms, position: vec3<f32>) -> SkyVertex {
    let world_pos = position + camera.camera_pos;
    let clip = depth::on_far_plane(camera.view_proj * vec4<f32>(world_pos, 1.0));
    return SkyVertex(clip, position, clip);
}
