//! What a frame of each still scene does today. **These only fall**: raising one takes a
//! reason on its line, and lowering the work lowers its line in the same change.
//! Bind groups: motion blur's four, the post chain's. Copies: the cascades
//! movers cast in, SSR's frame.

use super::budget::Budget;

pub const SMOKE: Budget = Budget {
    render_passes: 11,
    compute_passes: 0,
    buffer_writes: 17,
    bind_groups_created: 7,
    textures_created: 0,
    buffers_grown: 0,
    lists_remade: 0,
    texture_copies: 1,
    texels_copied: 4_194_304,
    surface_cache_rays: 0,
};

pub const SHOWROOM: Budget = Budget {
    // Raised for SSR's gather.
    render_passes: 35,
    compute_passes: 0,
    buffer_writes: 23,
    bind_groups_created: 9,
    textures_created: 0,
    buffers_grown: 0,
    lists_remade: 0,
    texture_copies: 2,
    texels_copied: 4_251_904,
    surface_cache_rays: 0,
};

// The lab draws a camera a room: raised from 56, 58 and 14 when the walls room added the
// seventh.
pub const LAB: Budget = Budget {
    // Raised for SSR's gather.
    render_passes: 62,
    compute_passes: 0,
    buffer_writes: 65,
    bind_groups_created: 15,
    textures_created: 0,
    buffers_grown: 0,
    lists_remade: 0,
    texture_copies: 1,
    texels_copied: 57_600,
    surface_cache_rays: 0,
};

/// A wood of LOD Groups, whose near trees sway and so cast each frame.
pub const GROVE: Budget = Budget {
    // Raised for SSR's gather.
    render_passes: 34,
    compute_passes: 1,
    buffer_writes: 27,
    bind_groups_created: 9,
    textures_created: 0,
    buffers_grown: 0,
    lists_remade: 0,
    texture_copies: 2,
    texels_copied: 4_251_904,
    surface_cache_rays: 0,
};

/// Between lavapipe's 6,058 and RTX 2060's 5,639.
pub const DOORWAY: Budget = Budget {
    render_passes: 37,
    compute_passes: 2,
    buffer_writes: 31,
    bind_groups_created: 9,
    textures_created: 0,
    buffers_grown: 0,
    lists_remade: 1,
    texture_copies: 2,
    texels_copied: 2_154_752,
    surface_cache_rays: 5_850,
};
