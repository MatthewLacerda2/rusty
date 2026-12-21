// `Overdraw`: not a per-surface value. The forward pass writes black here;
// `render::passes::overdraw` counts the layers and draws the ramp over the frame.
#define_import_path forward::view_modes::overdraw

#import forward::view_inputs::{ViewInputs, data}

fn color(v: ViewInputs) -> vec3<f32> {
    return data(vec3<f32>(0.0));
}
