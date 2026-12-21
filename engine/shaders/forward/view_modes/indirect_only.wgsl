// `IndirectOnly`: the indirect light and reflections alone, on white (its row's `white`).
#define_import_path forward::view_modes::indirect_only

#import forward::view_inputs::ViewInputs

fn color(v: ViewInputs) -> vec3<f32> {
    return v.indirect;
}
