// `ObjectData::in_bake`'s bits (`render::gpu::uniforms::pack_in_bake`): the baked flag, the
// density held at the page's cap, the detail layer's shift from bit 2, and the density's edge in
// texels from bit 16.

#define_import_path forward::bake_bits

fn in_bake_flag(packed: u32) -> bool {
    return (packed & 1u) != 0u;
}

fn in_bake_clamped(packed: u32) -> bool {
    return (packed & 2u) != 0u;
}

// In repeats, [0, 1); 0 for an object that is not static.
fn detail_shift(packed: u32) -> vec2<f32> {
    return vec2<f32>(vec2<u32>(packed >> 2u, packed >> 9u) & vec2<u32>(127u)) / 128.0;
}

fn lightmap_edge(packed: u32) -> f32 {
    return f32(packed >> 16u);
}
