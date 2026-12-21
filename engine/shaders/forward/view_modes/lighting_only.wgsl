// `LightingOnly`: direct plus indirect, on white (its row's `white`).
#define_import_path forward::view_modes::lighting_only

#import forward::view_inputs::ViewInputs

fn color(v: ViewInputs) -> vec3<f32> {
    return v.direct + v.indirect;
}
