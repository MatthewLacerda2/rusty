// One map, read down to a layer of `rt::shade`'s `t_rays_maps` (`rays::shade::maps`).

#import fullscreen

@group(0) @binding(0) var t_source: texture_2d<f32>;
@group(0) @binding(1) var s_source: sampler;

@vertex
fn vs_fullscreen(@builtin(vertex_index) vid: u32) -> @builtin(position) vec4<f32> {
    return fullscreen::triangle(vid);
}

@fragment
fn fs_resample(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(t_source));
    let lod = log2(max(max(size.x, size.y) / 256.0, 1.0));
    return textureSampleLevel(t_source, s_source, pos.xy / 256.0, lod);
}
