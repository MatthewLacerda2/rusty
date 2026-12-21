// `Normals`: the shading normal in world space as `n * 0.5 + 0.5`.
#define_import_path forward::view_modes::normals

#import forward::view_inputs::{ViewInputs, data}

fn color(v: ViewInputs) -> vec3<f32> {
    return data(v.normal * 0.5 + 0.5);
}
