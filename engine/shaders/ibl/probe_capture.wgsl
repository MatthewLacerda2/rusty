// A realtime reflection probe's capture, kept on the GPU (`ibl::realtime`): each rendered face
// is copied out of the HDR scene target into the capture cube's mip 0, mirrored as the bake's
// readback mirrors it (`faces::mirror_rows`) and cleaned as `cubemap_capture::sanitize` cleans
// it; then each mip is the box average of the one above (`reflection_prefilter::source`'s
// `halve`), the chain the prefilter reads. `cs_blocks` copies a level to what the BC6H encoder
// reads: whole blocks, a mip under 4×4 clamped out to one as `lightmap_page::bc6h_level` pads it,
// with every channel one the encoder holds.

// The largest finite half float: `cubemap_capture::HALF_MAX`.
const HALF_MAX: f32 = 65504.0;

@group(0) @binding(0) var t_face: texture_2d<f32>;
@group(0) @binding(1) var out_face: texture_storage_2d<rgba16float, write>;

@group(0) @binding(2) var t_above: texture_2d_array<f32>;
@group(0) @binding(3) var out_below: texture_storage_2d_array<rgba16float, write>;

@group(0) @binding(4) var t_level: texture_2d_array<f32>;
@group(0) @binding(5) var out_blocks: texture_storage_2d_array<rgba16float, write>;

// NaN to black, negatives to zero, +inf to `HALF_MAX`; NaN is told by its bits, as a compiler
// may fold `c != c` away.
fn clean(c: f32) -> f32 {
    if ((bitcast<u32>(c) & 0x7fffffffu) > 0x7f800000u) {
        return 0.0;
    }
    return clamp(c, 0.0, HALF_MAX);
}

@compute @workgroup_size(8, 8, 1)
fn cs_mirror(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = textureDimensions(t_face);
    if (id.x >= size.x || id.y >= size.y) {
        return;
    }
    let c = textureLoad(t_face, vec2<u32>(size.x - 1u - id.x, id.y), 0).rgb;
    textureStore(out_face, id.xy, vec4<f32>(clean(c.r), clean(c.g), clean(c.b), 1.0));
}

@compute @workgroup_size(8, 8, 1)
fn cs_halve(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = textureDimensions(out_below);
    if (id.x >= size.x || id.y >= size.y) {
        return;
    }
    let last = vec2<i32>(textureDimensions(t_above)) - 1;
    let at = vec2<i32>(id.xy) * 2;
    let face = i32(id.z);
    var sum = vec3<f32>(0.0);
    for (var k = 0; k < 4; k = k + 1) {
        let texel = min(at + vec2<i32>(k & 1, k >> 1u), last);
        sum += textureLoad(t_above, texel, face, 0).rgb;
    }
    textureStore(out_below, id.xy, id.z, vec4<f32>(sum * 0.25, 1.0));
}

// The BC6H encoder (`block_compression`'s `f32_to_f16_bits`) reads a half below this, 2^-14, as
// 2.0 or brighter, so a channel goes to the nearer of it and 0, off by at most 2^-15.
const HALF_MIN_NORMAL: f32 = 0.00006103515625;

fn encodable(c: vec3<f32>) -> vec3<f32> {
    let least = vec3<f32>(HALF_MIN_NORMAL);
    return select(vec3<f32>(0.0), max(c, least), c >= least * 0.5);
}

@compute @workgroup_size(8, 8, 1)
fn cs_blocks(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = textureDimensions(out_blocks);
    if (id.x >= size.x || id.y >= size.y) {
        return;
    }
    let last = vec2<i32>(textureDimensions(t_level)) - 1;
    let c = textureLoad(t_level, min(vec2<i32>(id.xy), last), i32(id.z), 0).rgb;
    textureStore(out_blocks, id.xy, id.z, vec4<f32>(encodable(c), 1.0));
}
