use super::assemble::{bake_source, composite_source, import_path, BAKE, COMPOSITE};
use super::*;
use crate::fixture::own;
use rusty_gpu::shaders::ShaderRegistry;

#[test]
fn every_module_names_itself_by_its_path() {
    for module in own().iter().filter_map(|e| e.module) {
        let source =
            std::fs::read_to_string(format!("{}/{module}", rusty_shadergen::engine_shader_dir()))
                .unwrap();
        let directive = format!("#define_import_path {}", import_path(module));
        assert!(source.contains(&directive), "{module} lacks `{directive}`");
    }
}

#[test]
fn an_effect_with_functions_has_a_module_and_one_without_has_none() {
    for e in own().iter() {
        let functions = !e.composite.is_empty() || !e.grade.is_empty();
        assert_eq!(functions, e.module.is_some(), "{}", e.name);
    }
}

#[test]
fn the_assembled_composite_and_bake_compose_without_a_gpu() {
    let mut registry = ShaderRegistry::new(rusty_shadergen::engine_shader_dir());
    assemble::register_modules(own(), &mut registry);
    let composite = registry.compose_source(&composite_source(own()), COMPOSITE);
    let entries: Vec<&str> = composite
        .entry_points
        .iter()
        .map(|e| e.name.as_str())
        .collect();
    assert_eq!(entries, ["vs_fullscreen", "fs_composite"]);
    let bake = registry.compose_source(&bake_source(own()), BAKE);
    assert_eq!(bake.entry_points[0].name, "cs_bake");
}
