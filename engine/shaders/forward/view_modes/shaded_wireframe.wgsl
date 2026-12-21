// `ShadedWireframe`: never reached. The camera uploads id 0 for it, so the forward pass draws
// `"Shaded"` and `passes::wireframe` the lines (`ViewMode::shader_id`); the row needs a file.
#define_import_path forward::view_modes::shaded_wireframe

#import forward::view_inputs::{ViewInputs, data}

fn color(v: ViewInputs) -> vec3<f32> {
    return data(vec3<f32>(0.0));
}
