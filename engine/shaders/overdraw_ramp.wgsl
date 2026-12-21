// `Overdraw`'s last pass: the layer count each pixel paid for (`render::passes::overdraw`) on the
// heat ramp, black for none, the top of the ramp at `TOP_LAYERS`, written as a data channel.

#import fullscreen
#import forward::view_inputs::{data, heat}

// Layers at the ramp's red end.
const TOP_LAYERS: f32 = 8.0;

@group(0) @binding(0) var t_count: texture_2d<f32>;

@vertex
fn vs_fullscreen(@builtin(vertex_index) vid: u32) -> @builtin(position) vec4<f32> {
    return fullscreen::triangle(vid);
}

@fragment
fn fs_ramp(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let layers = textureLoad(t_count, vec2<i32>(pos.xy), 0).r;
    let color = select(data(heat(layers / TOP_LAYERS)), vec3<f32>(0.0), layers < 0.5);
    return vec4<f32>(color, 1.0);
}
