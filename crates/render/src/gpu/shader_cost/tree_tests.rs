//! A tree is measured on its own files.

use super::costs;
use crate::gpu::shaders::{try_register_walk, ShaderRegistry};
use std::path::Path;

/// A copy of the engine's shaders without `leave_out` (and with `extra` written in).
fn copy_without(label: &str, leave_out: &str, extra: &[(&str, &str)]) -> String {
    let dir = rusty_test_support::temp::dir().join(label);
    let base = rusty_shadergen::engine_shader_dir();
    for name in crate::gpu::shaders::walk(Path::new(base)) {
        if name != leave_out {
            let to = dir.join(&name);
            std::fs::create_dir_all(to.parent().unwrap()).unwrap();
            std::fs::copy(format!("{base}/{name}"), to).unwrap();
        }
    }
    for (name, text) in extra {
        std::fs::write(dir.join(name), text).unwrap();
    }
    dir.to_string_lossy().into_owned()
}

#[test]
fn a_tree_without_a_module_still_measures_the_shaders_that_do_not_import_it() {
    let tree = copy_without("rusty-2933-lacks", "particles/gpu.wgsl", &[]);
    let (rows, failed) = costs(&tree);
    let all = costs(rusty_shadergen::engine_shader_dir()).0;
    assert!(!failed.is_empty(), "no shader imports particles::gpu");
    for (shader, why) in &failed {
        assert!(why.contains("particles/gpu.wgsl"), "{shader}: {why}");
        assert!(!rows.iter().any(|r| &r.shader == shader));
    }
    assert!(
        rows.len() * 2 > all.len(),
        "{} of {} rows",
        rows.len(),
        all.len()
    );
    assert!(rows.iter().any(|r| r.shader == "postfx/copy.wgsl"));
    std::fs::remove_dir_all(&tree).ok();
}

#[test]
fn a_broken_module_fails_the_shaders_that_import_it_and_not_the_walk() {
    let broken = "#define_import_path broken_2933\nfn nope( {";
    let user = "#import broken_2933\n@fragment fn fs_main() -> @location(0) vec4<f32> { broken_2933::nope(); return vec4<f32>(0.0); }";
    let tree = copy_without(
        "rusty-2933-broken",
        "",
        &[("broken_2933.wgsl", broken), ("user_2933.wgsl", user)],
    );
    // naga_oil reads a module's body when a shader imports it, so the walk registers it.
    let mut registry = ShaderRegistry::new(&tree);
    let (tops, modules) = try_register_walk(
        &mut registry,
        &tree,
        &rusty_shadergen::compose::listed(&tree),
    );
    assert!(tops.contains(&"user_2933.wgsl".to_string()));
    assert!(modules.is_empty(), "{modules:?}");
    let (rows, failed) = costs(&tree);
    assert!(
        failed.iter().any(|(s, _)| s == "user_2933.wgsl"),
        "{failed:?}"
    );
    assert_eq!(failed.len(), 1, "only the importer fails: {failed:?}");
    assert!(rows.iter().any(|r| r.shader == "postfx/copy.wgsl"));
    std::fs::remove_dir_all(&tree).ok();
}

#[test]
fn a_module_renamed_since_still_measures_every_shader() {
    // `common.wgsl` is listed and imports `sky::noise`, which this tree keeps in another file.
    let noise = std::fs::read_to_string(format!(
        "{}/sky/noise.wgsl",
        rusty_shadergen::engine_shader_dir()
    ))
    .unwrap();
    let tree = copy_without(
        "rusty-2933-renamed",
        "sky/noise.wgsl",
        &[("sky/value_noise.wgsl", &noise)],
    );
    let (rows, failed) = costs(&tree);
    let all = costs(rusty_shadergen::engine_shader_dir()).0;
    assert!(failed.is_empty(), "{failed:?}");
    assert_eq!(rows.len(), all.len());
    std::fs::remove_dir_all(&tree).ok();
}

#[test]
fn a_wgsl_file_that_cannot_be_read_is_a_failure_with_its_path() {
    let tree = copy_without("rusty-2933-unread", "", &[]);
    std::fs::write(format!("{tree}/unread_2933.wgsl"), [0xff, 0xfe, 0xfd]).unwrap();
    let (rows, failed) = costs(&tree);
    let (_, why) = failed
        .iter()
        .find(|(s, _)| s == "unread_2933.wgsl")
        .unwrap_or_else(|| panic!("not reported: {failed:?}"));
    assert!(why.contains("unread_2933.wgsl"), "{why}");
    assert!(rows.iter().any(|r| r.shader == "postfx/copy.wgsl"));
    std::fs::remove_dir_all(&tree).ok();
}
