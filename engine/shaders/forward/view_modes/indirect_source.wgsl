// `IndirectSource`: a flat tint per source of indirect diffuse, shaded by facing.
#define_import_path forward::view_modes::indirect_source

#import forward::view_inputs::{ViewInputs, tint_by_facing}

// sRGB bytes / 255, as `docs/api/Camera.md` lists them.
fn source_tint(source: u32) -> vec3<f32> {
    switch source {
        case 1u: { return vec3<f32>(0.2, 0.8, 0.2); }
        case 2u: { return vec3<f32>(0.2, 0.4, 1.0); }
        case 3u: { return vec3<f32>(0.9, 0.3, 0.9); }
        case 4u: { return vec3<f32>(1.0, 0.4, 0.1); }
        case 5u: { return vec3<f32>(1.0, 0.9, 0.2); }
        default: { return vec3<f32>(0.1, 0.1, 0.1); }
    }
}

fn color(v: ViewInputs) -> vec3<f32> {
    return tint_by_facing(source_tint(v.source), v);
}
