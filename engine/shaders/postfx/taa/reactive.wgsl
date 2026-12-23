#define_import_path postfx::taa::reactive

#import postfx::taa::io::{taa, t_reactive}

// The 3×3's max: a translucent edge the jitter moves stays reactive.
fn reactivity(p: vec2<i32>, camera: f32) -> f32 {
    if (taa.jitter.z < 0.5) {
        return 0.0;
    }
    let last = vec2<i32>(textureDimensions(t_reactive)) - 1;
    var r = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let v = textureLoad(t_reactive, clamp(p + vec2<i32>(x, y), vec2<i32>(0), last), 0).r;
            // Only the pixel's own camera's or a higher one's translucents count: a window behind
            // a viewmodel's gun leaves the gun alone.
            let drawn_by = floor(v);
            if (v > 0.0 && drawn_by >= camera) {
                r = max(r, v - drawn_by);
            }
        }
    }
    return r;
}
