// A material record's index in one half-float channel, exact: one normal half each, which no
// target flushes or rounds. Written as the `f32` of the same value.

#define_import_path lighting::record_texel

// Ten bits of fraction under each of a half's 30 exponents, then the same below zero.
const NORMALS: u32 = 30720u;
// Past it an index has no half left.
const MOST: u32 = 61440u;
// An `f32`'s exponent bits for a half's least, 2^-14.
const LEAST: u32 = 113u;

fn pack(record: u32) -> f32 {
    let half = record % NORMALS;
    let sign = (record / NORMALS) << 31u;
    return bitcast<f32>(sign | (((half >> 10u) + LEAST) << 23u) | ((half & 1023u) << 13u));
}

fn unpack(texel: f32) -> u32 {
    let bits = bitcast<u32>(texel);
    let half = ((((bits >> 23u) & 255u) - LEAST) << 10u) | ((bits >> 13u) & 1023u);
    return half + (bits >> 31u) * NORMALS;
}
