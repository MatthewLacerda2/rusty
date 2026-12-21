// `Roughness`: perceptual roughness, 0 black to 1 white.
#define_import_path forward::view_modes::roughness

#import forward::view_inputs::{ViewInputs, data}

fn color(v: ViewInputs) -> vec3<f32> {
    return data(vec3<f32>(v.roughness));
}
