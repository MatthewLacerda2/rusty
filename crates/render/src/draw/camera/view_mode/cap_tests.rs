//! `LightCount`'s ramp tops out at the cluster cap, so the shader's constant must equal the
//! Rust one.

use crate::clusters::MAX_CLUSTER_LIGHTS;

#[test]
fn the_light_count_cap_is_the_cluster_cap() {
    let at =
        rusty_core::project::checkout().join("engine/shaders/forward/view_modes/light_count.wgsl");
    let wgsl = std::fs::read_to_string(&at).unwrap_or_else(|e| panic!("{}: {e}", at.display()));
    let want = format!("const LIGHT_COUNT_CAP: f32 = {}.0;", MAX_CLUSTER_LIGHTS);
    assert!(
        wgsl.contains(&want),
        "view_modes/light_count.wgsl lacks `{want}`"
    );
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

/// Every `.wgsl` file under `dir`, recursively, as (path, text).
fn shaders(dir: &std::path::Path, out: &mut Vec<(std::path::PathBuf, String)>) {
    for entry in std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())) {
        let path = entry.unwrap().path();
        if path.is_dir() {
            shaders(&path, out);
        } else if path.extension().is_some_and(|e| e == "wgsl") {
            let text = std::fs::read_to_string(&path).unwrap();
            out.push((path, text));
        }
    }
}

#[test]
fn the_packed_level_shift_and_mask_are_the_rust_packing() {
    use crate::lod::{LEVEL_SHIFT, STILL};
    let at = rusty_core::project::checkout().join("engine/shaders/forward/bindings.wgsl");
    let wgsl = std::fs::read_to_string(&at).unwrap_or_else(|e| panic!("{}: {e}", at.display()));
    let mask = format!("0x{:08X}u", STILL - 1);
    assert!(
        wgsl.contains(&format!("packed & {mask}")),
        "bindings.wgsl lacks the mask {mask}"
    );
    assert!(
        wgsl.contains(&format!("packed >> {LEVEL_SHIFT}u")),
        "bindings.wgsl lacks the shift"
    );
    assert!(
        wgsl.contains(&format!("(packed & 0x{STILL:08X}u) != 0u")),
        "bindings.wgsl's stands_still lacks the bit"
    );
}

#[test]
fn the_baked_flag_mask_is_the_rust_flag_bit() {
    let flag = crate::gpu::uniforms::pack_in_bake(true, Default::default());
    assert_eq!(flag.count_ones(), 1, "the baked flag is one bit");
    let at = rusty_core::project::checkout().join("engine/shaders/forward/bake_bits.wgsl");
    let wgsl = std::fs::read_to_string(&at).unwrap_or_else(|e| panic!("{}: {e}", at.display()));
    assert!(
        wgsl.contains(&format!("(packed & {flag}u) != 0u")),
        "bake_bits.wgsl's in_bake_flag lacks the mask {flag}u"
    );
}

#[test]
fn only_the_masking_helpers_read_the_packed_proxy_value_raw() {
    let dir = rusty_core::project::checkout().join("engine/shaders");
    let mut all = Vec::new();
    shaders(&dir, &mut all);
    for (path, text) in &all {
        for (n, line) in text.lines().enumerate() {
            let raw = line.contains("instance.z") || line.contains(".proxy_volume");
            let helpers = ["proxy_volume_of(", "lod_level_of(", "stands_still("];
            let helper = helpers.iter().any(|h| line.contains(h));
            // The two helpers' own declarations and the readers that hand the raw value
            // to a function that masks it (`proxy_irradiance`, `probe_irradiance`).
            let handed = line.contains("proxy_irradiance(") || line.contains("probe_irradiance(");
            let decl = line.contains("proxy_volume: u32") || line.contains("fn proxy_volume_of");
            // The vertex stage's copy into `VertexOutput::instance`: the fragment readers mask it.
            let carried = line.contains("out.instance = ");
            // A clump of grass, or a `Gpu` particle, sits where instances would, in several.
            let clump = line.contains("words[");
            let bare = line.trim_start().starts_with("//");
            if raw && !helper && !handed && !decl && !carried && !clump && !bare {
                panic!(
                    "{}:{}: reads the packed proxy value raw: {}",
                    path.display(),
                    n + 1,
                    line.trim()
                );
            }
        }
    }
}

/// `ObjectData::in_bake` packs four things (`render::gpu::uniforms`'s `pack_in_bake`), so a
/// shader reads it only through its helpers, never raw.
#[test]
fn only_the_in_bake_helpers_read_the_packed_value_raw() {
    let dir = rusty_core::project::checkout().join("engine/shaders");
    let mut all = Vec::new();
    shaders(&dir, &mut all);
    for (path, text) in &all {
        for (n, line) in text.lines().enumerate() {
            if !line.contains(".in_bake") || line.trim_start().starts_with("//") {
                continue;
            }
            let helper = [
                "in_bake_flag(",
                "in_bake_clamped(",
                "lightmap_edge(",
                "detail_shift(",
            ]
            .iter()
            .any(|h| line.contains(h));
            assert!(
                helper,
                "{}:{}: reads `in_bake` raw: {}",
                path.display(),
                n + 1,
                line.trim()
            );
        }
    }
}
