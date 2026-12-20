//! `LightCount`'s ramp tops out at the cluster cap, so the shader's constant must equal the
//! Rust one.

use crate::clusters::MAX_CLUSTER_LIGHTS;

#[test]
fn the_light_count_cap_is_the_cluster_cap() {
    let at = rusty_core::project::checkout().join("engine/shaders/forward/view_mode.wgsl");
    let wgsl = std::fs::read_to_string(&at).unwrap_or_else(|e| panic!("{}: {e}", at.display()));
    let want = format!("const LIGHT_COUNT_CAP: f32 = {}.0;", MAX_CLUSTER_LIGHTS);
    assert!(wgsl.contains(&want), "view_mode.wgsl lacks `{want}`");
}

#[test]
fn the_mip_level_clamp_is_the_trilinear_anisotropy() {
    let at = rusty_core::project::checkout().join("engine/shaders/forward/mip_level.wgsl");
    let wgsl = std::fs::read_to_string(&at).unwrap_or_else(|e| panic!("{}: {e}", at.display()));
    let want = format!(
        "const ANISO_CLAMP: f32 = {}.0;",
        crate::gpu::textures::TRILINEAR_ANISOTROPY
    );
    assert!(wgsl.contains(&want), "mip_level.wgsl lacks `{want}`");
}
