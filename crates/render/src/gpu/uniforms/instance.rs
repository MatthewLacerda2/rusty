//! Both records mirror their namesakes in `engine/shaders/forward/bindings.wgsl`: change both
//! together.

use rusty_lighting::lightmap::Density;

/// `ObjectData::in_bake`'s bits, read by `forward::bake_bits`: bit 0 the baked flag, bit 1 the
/// density held at the page's cap, bits 2..15 the detail layer's shift (`draw::detail`), bits
/// 16..31 the density's edge in texels (0 for none).
const CLAMPED_BIT: u32 = 1 << 1;
const DETAIL_SHIFT: u32 = 2;
/// The shift's bits of `in_bake`.
pub(crate) const DETAIL_MASK: u32 = 0xFFFC;
const EDGE_SHIFT: u32 = 16;

/// `hash`'s low bits, 7 a coordinate, where `forward::bake_bits::detail_shift` reads them.
pub(crate) fn pack_detail_shift(hash: u64) -> u32 {
    ((hash as u32) << DETAIL_SHIFT) & DETAIL_MASK
}

pub(crate) fn pack_in_bake(baked: bool, density: Density) -> u32 {
    debug_assert!(
        density.edge < 1 << (32 - EDGE_SHIFT),
        "an edge past 16 bits"
    );
    u32::from(baked) | (u32::from(density.clamped) * CLAMPED_BIT) | (density.edge << EDGE_SHIFT)
}

#[repr(C)]
#[derive(Copy, Clone, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct ObjectData {
    pub model_matrix: [f32; 16],
    pub use_sh: u32,
    pub lightmap_page: u32,
    pub lightmap_directional: u32,
    pub in_bake: u32,
    pub lightmap_st: [f32; 4],
    pub sh: [[f32; 4]; 9],
    pub occlusion: [f32; 4],
}

impl ObjectData {
    pub(crate) const IDENTITY: Self = Self {
        model_matrix: glam::Mat4::IDENTITY.to_cols_array(),
        use_sh: 0,
        lightmap_page: 0,
        lightmap_directional: 0,
        in_bake: 0,
        lightmap_st: [0.0; 4],
        sh: [[0.0; 4]; 9],
        occlusion: [1.0; 4],
    };
}

#[repr(C)]
#[derive(Copy, Clone, Debug, PartialEq, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct InstanceData {
    pub object: u32,
    // Each field below is 0 for none: the sky alone, no proxy volume, no motion history.
    pub reflection_probe: u32,
    pub proxy_volume: u32,
    /// The low 24 bits; `lod::packed_motion` keeps a cross-fade over them.
    pub motion: u32,
}

impl InstanceData {
    pub(crate) const fn of(object: u32) -> Self {
        Self {
            object,
            reflection_probe: 0,
            proxy_volume: 0,
            motion: 0,
        }
    }

    pub(crate) const IDENTITY: Self = Self::of(0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn in_bake_packs_the_flag_the_clamp_and_the_edge() {
        let none = Density::default();
        assert_eq!(pack_in_bake(false, none), 0);
        assert_eq!(
            pack_in_bake(true, none),
            1,
            "the flag alone reads as before"
        );
        let edge = Density {
            edge: 16,
            clamped: false,
        };
        let packed = pack_in_bake(true, edge);
        assert_eq!(packed & 1, 1);
        assert_eq!(packed >> EDGE_SHIFT, 16);
        assert_eq!(packed & CLAMPED_BIT, 0);
        let held = Density {
            edge: 1024,
            clamped: true,
        };
        let packed = pack_in_bake(false, held);
        assert_eq!(packed & 1, 0, "an unbaked mesh keeps its flag clear");
        assert_eq!(packed & CLAMPED_BIT, CLAMPED_BIT);
        assert_eq!(packed >> EDGE_SHIFT, 1024);
    }

    #[test]
    fn a_detail_shift_leaves_the_other_bits_alone() {
        let others = CLAMPED_BIT | 1 | (u32::MAX << EDGE_SHIFT);
        assert_eq!(pack_detail_shift(u64::MAX), !others);
        assert_eq!(pack_detail_shift(0b1_0000_0001), 0b100_0000_0100);
    }

    #[test]
    fn records_keep_the_shader_layouts_size() {
        assert_eq!(
            std::mem::size_of::<ObjectData>(),
            64 + 16 + 16 + 9 * 16 + 16
        );
        assert_eq!(std::mem::size_of::<InstanceData>(), 16);
    }
}
