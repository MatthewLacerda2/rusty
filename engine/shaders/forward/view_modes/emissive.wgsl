// `Emissive`: the emitted colour, after its map.
#define_import_path forward::view_modes::emissive

#import forward::view_inputs::ViewInputs

fn color(v: ViewInputs) -> vec3<f32> {
    return v.emissive;
}
