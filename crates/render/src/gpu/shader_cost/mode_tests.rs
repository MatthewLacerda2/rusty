//! A tree's debug view modes: measured as the tree holds them, never as the head's rows say.

use super::costs;
use std::path::Path;

fn tree(label: &str) -> String {
    let dir = rusty_test_support::temp::dir().join(label);
    let base = rusty_shadergen::engine_shader_dir();
    for name in crate::gpu::shaders::walk(Path::new(base)) {
        let to = dir.join(&name);
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        std::fs::copy(format!("{base}/{name}"), to).unwrap();
    }
    dir.to_string_lossy().into_owned()
}

fn measures_shader(tree: &str) {
    let (rows, failed) = costs(tree);
    assert!(failed.is_empty(), "{failed:?}");
    assert!(rows.iter().any(|r| r.shader == "shader.wgsl"));
}

#[test]
fn the_heads_table_holds_the_forward_shaders_entry_points_and_no_failure() {
    let (rows, failed) = costs(rusty_shadergen::engine_shader_dir());
    assert!(failed.is_empty(), "{failed:?}");
    let entries: Vec<_> = rows.iter().filter(|r| r.shader == "shader.wgsl").collect();
    assert!(entries.len() > 1, "{entries:?}");
}

#[test]
fn a_base_without_one_modes_file_still_measures_the_forward_shader() {
    let tree = tree("rusty-2933-mode-lacks");
    std::fs::remove_file(format!("{tree}/forward/view_modes/albedo.wgsl")).unwrap();
    measures_shader(&tree);
    std::fs::remove_dir_all(&tree).ok();
}

#[test]
fn a_base_before_the_registry_with_one_self_contained_file_still_measures_it() {
    let tree = tree("rusty-2933-mode-old");
    std::fs::remove_dir_all(format!("{tree}/forward/view_modes")).unwrap();
    // Newer than such a base, and it reads the registry.
    std::fs::remove_file(format!("{tree}/stand_in.wgsl")).unwrap();
    let old = "#define_import_path forward::view_mode\n\
        #import common::DecalSurface\n\
        #import forward::mapping::MapCoords\n\
        fn debug_view() -> bool { return false; }\n\
        fn lights_white() -> bool { return false; }\n\
        fn lightmap_uv(baked: vec2<f32>, raw: vec2<f32>) -> vec2<f32> { return baked; }\n\
        fn lit(surface: DecalSurface, N: vec3<f32>, V: vec3<f32>, emissive: vec3<f32>, ao: f32, direct: vec3<f32>, indirect: vec3<f32>, source: u32, lights: u32, at: vec3<f32>, maps: MapCoords, instance: vec3<u32>, uv: vec2<f32>) -> vec3<f32> { return emissive; }\n\
        fn unlit(color: vec3<f32>, normal: vec3<f32>, at: vec3<f32>, maps: MapCoords, instance: vec3<u32>, uv: vec2<f32>) -> vec3<f32> { return color; }\n";
    std::fs::write(format!("{tree}/forward/view_mode.wgsl"), old).unwrap();
    measures_shader(&tree);
    std::fs::remove_dir_all(&tree).ok();
}
