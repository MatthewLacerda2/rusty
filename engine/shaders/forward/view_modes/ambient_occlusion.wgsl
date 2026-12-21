// `AmbientOcclusion`: the occlusion indirect light gets.
#define_import_path forward::view_modes::ambient_occlusion

#import forward::view_inputs::{ViewInputs, data}

fn color(v: ViewInputs) -> vec3<f32> {
    return data(vec3<f32>(v.occlusion));
}
