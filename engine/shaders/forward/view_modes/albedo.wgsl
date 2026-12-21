// `Albedo`: the base colour after its map, detail map and decals, unshaded.
#define_import_path forward::view_modes::albedo

#import forward::view_inputs::ViewInputs

fn color(v: ViewInputs) -> vec3<f32> {
    return v.albedo;
}
