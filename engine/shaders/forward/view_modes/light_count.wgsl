// `LightCount`: the local lights the pixel's cluster lists, on a heat ramp.
#define_import_path forward::view_modes::light_count

#import forward::view_inputs::{ViewInputs, data, heat}

// The most local lights a cluster lists, `render::clusters::MAX_CLUSTER_LIGHTS`: the top of
// the ramp.
const LIGHT_COUNT_CAP: f32 = 32.0;

fn color(v: ViewInputs) -> vec3<f32> {
    return data(heat(v.lights / LIGHT_COUNT_CAP));
}
