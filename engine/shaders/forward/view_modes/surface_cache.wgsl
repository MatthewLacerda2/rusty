// `SurfaceCache`: not a per-surface value. The forward pass writes a dark grey, which stays where
// no patch is held or the effect is off; `surface_cache/view.wgsl` draws the patches over it.
#define_import_path forward::view_modes::surface_cache

#import forward::view_inputs::{ViewInputs, tint_by_facing}

fn color(v: ViewInputs) -> vec3<f32> {
    return tint_by_facing(vec3<f32>(0.1), v);
}
