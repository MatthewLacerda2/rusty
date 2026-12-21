// `ShadowCascades`: a flat tint per sun cascade, shaded by facing.
#define_import_path forward::view_modes::shadow_cascades

#import forward::view_inputs::{ViewInputs, tint_by_facing}

// sRGB bytes / 255; -1 is no cascade.
fn cascade_tint(c: i32) -> vec3<f32> {
    switch c {
        case 0: { return vec3<f32>(230.0, 70.0, 70.0) / 255.0; }
        case 1: { return vec3<f32>(70.0, 200.0, 70.0) / 255.0; }
        case 2: { return vec3<f32>(70.0, 110.0, 240.0) / 255.0; }
        case 3: { return vec3<f32>(230.0, 210.0, 60.0) / 255.0; }
        default: { return vec3<f32>(26.0, 26.0, 26.0) / 255.0; }
    }
}

fn color(v: ViewInputs) -> vec3<f32> {
    return tint_by_facing(cascade_tint(v.cascade), v);
}
