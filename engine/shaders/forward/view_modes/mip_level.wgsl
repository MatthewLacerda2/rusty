// `MipLevel`: the base colour map's mip level on a heat ramp, magenta below 0, grey with no map.
#define_import_path forward::view_modes::mip_level

#import forward::view_inputs::{NO_MAP_MIP, ViewInputs, data, heat}

fn color(v: ViewInputs) -> vec3<f32> {
    if (v.mip >= NO_MAP_MIP) {
        return data(vec3<f32>(0.5));
    }
    let l = select(v.mip, 0.0, abs(v.mip) < 0.01);
    if (l < 0.0) {
        return data(vec3<f32>(1.0, 0.0, 1.0));
    }
    return data(heat(l / 8.0));
}
