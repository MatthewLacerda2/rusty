use super::{costs, sizes};
use crate::gpu::shaders::{register_walk, ShaderRegistry};
use std::path::Path;

/// Every `*.rs` under `dir`.
fn sources(dir: &Path, out: &mut Vec<String>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(std::fs::read_to_string(&path).unwrap());
        }
    }
}

/// The `.wgsl` names the renderer asks its registry to load by a literal.
fn loaded_by_literal() -> Vec<String> {
    let mut files = Vec::new();
    sources(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut files,
    );
    let mut names = Vec::new();
    for text in files {
        for call in text.split("load(device, \"").skip(1) {
            let name = call.split('"').next().unwrap_or_default();
            if name.ends_with(".wgsl") {
                names.push(name.to_string());
            }
        }
    }
    names.sort();
    names.dedup();
    names
}

#[test]
fn every_shader_the_renderer_loads_is_in_the_table() {
    let (rows, failed) = costs(rusty_shadergen::engine_shader_dir()).unwrap();
    assert!(
        failed.is_empty(),
        "shaders that did not measure: {failed:?}"
    );
    let loaded = loaded_by_literal();
    assert!(loaded.len() > 20, "the scan found {} loads", loaded.len());
    for name in loaded {
        assert!(
            rows.iter().any(|r| r.shader == name),
            "{name} is loaded by the renderer and missing from the table"
        );
    }
}

#[test]
fn the_table_names_the_entry_points_the_registry_composes() {
    let base = rusty_shadergen::engine_shader_dir();
    let (rows, _) = costs(base).unwrap();
    let mut registry = ShaderRegistry::new(base);
    let name = "postfx/ssr_rays.wgsl";
    let source = std::fs::read_to_string(format!("{base}/{name}")).unwrap();
    for walked in register_walk(&mut registry, base) {
        registry.compose_source(
            &std::fs::read_to_string(format!("{base}/{walked}")).unwrap(),
            &walked,
        );
    }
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

/// A fragment shader whose helper is called `calls` times.
fn spirv_of_helper_called(calls: usize) -> Vec<u32> {
    let body: String = (0..calls)
        .map(|i| format!("    x = x + helper(x + {i}.0);\n"))
        .collect();
    let source = format!(
        "fn helper(v: f32) -> f32 {{ return sin(v) * cos(v) + sqrt(abs(v)) * exp(v); }}\n\
         @fragment fn fs_main(@location(0) a: f32) -> @location(0) vec4<f32> {{\n\
         var x = a;\n{body}    return vec4<f32>(x);\n}}"
    );
    let module = naga::front::wgsl::parse_str(&source).unwrap();
    let info = naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .unwrap();
    naga::back::spv::write_vec(&module, &info, &naga::back::spv::Options::default(), None).unwrap()
}

#[test]
fn a_function_called_twice_counts_twice_once_inlined() {
    let (once_total, once) = sizes(&spirv_of_helper_called(1));
    let (twice_total, twice) = sizes(&spirv_of_helper_called(2));
    assert!(once > once_total / 2, "the helper is most of the module");
    // The module holds the helper once either way; the inlined entry doubles its body.
    assert!(
        twice_total - once_total < 10,
        "{once_total} vs {twice_total}"
    );
    assert!(twice > once + once / 2, "inlined: {once} then {twice}");
}

#[test]
fn a_stream_cut_short_counts_what_it_read() {
    let words = spirv_of_helper_called(1);
    assert_eq!(sizes(&words[..5]), (0, 0));
    let (total, _) = sizes(&words[..words.len() - 3]);
    assert!(total > 0);
}
