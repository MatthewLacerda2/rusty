// What the opaque pass leaves SSIL in the HDR alpha above one bounce: the realtime share of the
// pixel's colour and its diffuse response (what it passes on of the light that reaches it), as
// the payload of one `Rgba16Float` lane (`ssr_surface::f16_of`). `postfx/ssil.wgsl` unpacks it.
// The alpha may not be blended or filtered before that.

#define_import_path lighting::ssil_alpha

#import lighting::screen_space::ign
#import lighting::ssr_surface::{PAYLOADS, f16_of, payload_of}

// 15 shares by 16³ responses fill the two signs' normal numbers exactly.
const SHARE_TOP: f32 = 14.0;
const RESPONSE_TOP: f32 = 15.0;

struct Bounced {
    share: f32,
    response: vec3<f32>,
};

// The square of `level / top`: finer steps in the dark. Dithered between two levels so that it
// averages to `x`; 0 and 1 are exact.
fn level_of(x: f32, top: f32, noise: f32) -> u32 {
    let lo = min(floor(sqrt(saturate(x)) * top), top - 1.0);
    let base = lo * lo;
    let step = 2.0 * lo + 1.0;
    return u32(lo + f32((saturate(x) * top * top - base) / step > noise));
}

fn value_of(level: u32, top: f32) -> f32 {
    let root = f32(level) / top;
    return root * root;
}

fn pack(b: Bounced, frag: vec2<f32>) -> f32 {
    // `ign` is below 1 and may be 0; a value on a level never rounds up.
    let share = level_of(b.share, SHARE_TOP, ign(frag));
    let r = level_of(b.response.r, RESPONSE_TOP, ign(frag + 11.0));
    let g = level_of(b.response.g, RESPONSE_TOP, ign(frag + 23.0));
    let blue = level_of(b.response.b, RESPONSE_TOP, ign(frag + 37.0));
    let payload = (((share * 16u + r) * 16u) + g) * 16u + blue;
    let lane = f16_of(payload % PAYLOADS);
    return select(lane, -lane, payload >= PAYLOADS);
}

fn unpack(a: f32) -> Bounced {
    let payload = payload_of(abs(a)) + select(0u, PAYLOADS, a < 0.0);
    let colour = vec3<u32>(payload >> 8u, payload >> 4u, payload) & vec3<u32>(15u);
    return Bounced(
        value_of(payload >> 12u, SHARE_TOP),
        vec3<f32>(value_of(colour.r, RESPONSE_TOP), value_of(colour.g, RESPONSE_TOP), value_of(colour.b, RESPONSE_TOP)),
    );
}
