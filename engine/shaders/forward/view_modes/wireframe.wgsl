// `Wireframe`: the surfaces are black; `passes::wireframe` draws the lines over them.
#define_import_path forward::view_modes::wireframe

#import forward::view_inputs::{ViewInputs, data}

fn color(v: ViewInputs) -> vec3<f32> {
    return data(vec3<f32>(0.0));
}
