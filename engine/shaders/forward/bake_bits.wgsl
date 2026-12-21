// `ObjectData::in_bake`'s bits (`render::gpu::uniforms::pack_in_bake`): the baked flag, the
// density held at the page's cap, and the density's edge in texels above bit 16.

#define_import_path forward::bake_bits

fn in_bake_flag(packed: u32) -> bool {
    return (packed & 1u) != 0u;
}

fn in_bake_clamped(packed: u32) -> bool {
    return (packed & 2u) != 0u;
}

fn lightmap_edge(packed: u32) -> f32 {
    return f32(packed >> 16u);
}
