//! The table lists what the renderer loads.

use super::costs;
use crate::gpu::shaders::{register_walk, ShaderRegistry};
use rusty_shadergen::compose;
use std::path::Path;

/// Every non-test `*.rs` under `dir`, outside the shader registry itself.
fn sources(dir: &Path, out: &mut Vec<String>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if path.is_dir() {
            if name != "shaders" {
                sources(&path, out);
            }
        } else if name.ends_with(".rs") && !name.contains("test") {
            out.push(std::fs::read_to_string(&path).unwrap());
        }
    }
}

/// Of every crate, so one the renderer is split into is held without a line here.
fn renderer_sources() -> Vec<String> {
    let mut files = Vec::new();
    for member in std::fs::read_dir(rusty_core::project::checkout().join("crates")).unwrap() {
        let src = member.unwrap().path().join("src");
        if src.is_dir() {
            sources(&src, &mut files);
        }
    }
    files
}

/// Every `"…/x.wgsl"` literal the renderer's code holds: a name passed to `load` through a
/// variable is a literal where it is written down. An `include_str!`
/// path (`../`) names no shader to load.
fn wgsl_literals() -> Vec<String> {
    let mut names = Vec::new();
    for text in renderer_sources() {
        for piece in text.split('"').skip(1).step_by(2) {
            let name = piece.trim();
            let path = name.starts_with("../") || name.contains(char::is_whitespace);
            if name.ends_with(".wgsl") && !path {
                names.push(name.to_string());
            }
        }
    }
    names.sort();
    names.dedup();
    names
}

fn is_top_level(base: &str, name: &str) -> bool {
    std::fs::read_to_string(format!("{base}/{name}"))
        .is_ok_and(|s| !s.contains("#define_import_path") && !compose::MODULES.contains(&name))
}

#[test]
fn every_shader_the_renderer_loads_is_in_the_table() {
    let base = rusty_shadergen::engine_shader_dir();
    let (rows, failed) = costs(base);
    assert!(
        failed.is_empty(),
        "shaders that did not measure: {failed:?}"
    );
    let named: Vec<String> = wgsl_literals()
        .into_iter()
        .filter(|n| is_top_level(base, n))
        .collect();
    assert!(named.len() > 20, "the scan found {} shaders", named.len());
    for name in named {
        assert!(
            rows.iter().any(|r| r.shader == name),
            "{name} is named by the renderer and missing from the table"
        );
    }
}

#[test]
fn every_shader_the_renderer_assembles_is_in_the_table() {
    let sites: usize = renderer_sources()
        .iter()
        .map(|t| t.matches(".load_source(").count())
        .sum();
    let (rows, _) = costs(rusty_shadergen::engine_shader_dir());
    for (shader, entry) in [
        ("postfx/composite (assembled)", "fs_composite"),
        ("postfx/lut_bake (assembled)", "cs_bake"),
    ] {
        assert!(
            rows.iter().any(|r| r.shader == shader && r.entry == entry),
            "{shader}::{entry} is loaded through `load_source` and missing from the table"
        );
    }
    assert_eq!(sites, 2, "a `load_source` call needs a row in the table");
}

#[test]
fn the_table_names_the_entry_points_the_registry_composes() {
    let base = rusty_shadergen::engine_shader_dir();
    let (rows, _) = costs(base);
    let mut registry = ShaderRegistry::new(base);
    let name = "postfx/ssr_rays.wgsl";
    let source = std::fs::read_to_string(format!("{base}/{name}")).unwrap();
    register_walk(&mut registry, base);
    let composed = registry.compose_source(&source, name);
    for entry in &composed.entry_points {
        assert!(
            rows.iter()
                .any(|r| r.shader == name && r.entry == entry.name),
            "{name}::{} composes and is not in the table",
            entry.name
        );
    }
}
