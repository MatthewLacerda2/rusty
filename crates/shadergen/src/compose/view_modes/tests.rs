use super::{dispatch, files, sources, DIR};
use crate::compose::{compose, composer_with_common};
use rusty_core::view_mode::{add, snake, Row, VIEW_MODES};

fn on_disk(base: &str) -> Vec<String> {
    let mut found: Vec<String> = std::fs::read_dir(format!("{base}/{DIR}"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .map(|name| format!("{DIR}/{name}"))
        .collect();
    found.sort();
    found
}

#[test]
fn the_folder_holds_one_file_per_mode_and_nothing_else() {
    let mut want = files(VIEW_MODES);
    want.sort();
    assert_eq!(
        on_disk(crate::engine_shader_dir()),
        want,
        "engine/shaders/{DIR}/ holds one <name>.wgsl per row of VIEW_MODES but \"Shaded\": \
         add the missing file or row, or remove the stray"
    );
}

#[test]
fn each_mode_file_is_its_module_with_a_color_function() {
    let base = crate::engine_shader_dir();
    for row in VIEW_MODES.iter().filter(|r| r.id != 0) {
        let (path, source) = &sources(base, &[*row]).unwrap()[0];
        let module = format!(
            "#define_import_path forward::view_modes::{}",
            snake(row.name)
        );
        assert!(source.contains(&module), "{path} lacks `{module}`");
        let color = "fn color(v: ViewInputs) -> vec3<f32>";
        assert!(source.contains(color), "{path} lacks `{color}`");
    }
}

#[test]
fn the_dispatch_calls_each_mode_by_its_id_and_whitens_only_white_rows() {
    let wgsl = dispatch(VIEW_MODES);
    for row in VIEW_MODES.iter().filter(|r| r.id != 0) {
        let case = format!(
            "if (m == {}u) {{\n        return {}::color(v);",
            row.id,
            snake(row.name)
        );
        assert!(wgsl.contains(&case), "no case for {}: {wgsl}", row.name);
        let whitened = wgsl.contains(&format!("m == {}u ||", row.id))
            || wgsl.contains(&format!("m == {}u;", row.id));
        assert_eq!(whitened, row.white, "{}'s white flag: {wgsl}", row.name);
    }
    assert!(!wgsl.contains("m == 0u"), "\"Shaded\" has no case");
    let plain = [Row {
        name: "Albedo",
        id: 1,
        white: false,
    }];
    assert!(dispatch(&plain).contains("return false;"), "no white row");
}

#[test]
fn a_row_without_its_file_is_an_error_naming_the_mode() {
    let row = Row {
        name: "NoSuchMode",
        id: 900,
        white: false,
    };
    let err = sources(crate::engine_shader_dir(), &[row]).expect_err("no file");
    assert!(err.contains("`NoSuchMode` has a row but no file"), "{err}");
    assert!(err.contains("no_such_mode.wgsl"), "{err}");
}

/// A row and a file are all a mode needs: the forward shader composes with it dispatched.
#[test]
fn an_added_row_and_file_compose_into_the_forward_shader() {
    let row = Row {
        name: "Throwaway",
        id: 901,
        white: true,
    };
    add(
        row,
        "#define_import_path forward::view_modes::throwaway\n\
         #import forward::view_inputs::ViewInputs\n\
         fn color(v: ViewInputs) -> vec3<f32> { return v.normal; }\n",
    );
    let base = crate::engine_shader_dir();
    let mut composer = composer_with_common(base).unwrap();
    let source = std::fs::read_to_string(format!("{base}/shader.wgsl")).unwrap();
    compose(&mut composer, &source, "shader.wgsl").expect("composes with the added mode");
    let wgsl = dispatch(&rusty_core::view_mode::rows());
    assert!(wgsl.contains("return throwaway::color(v);"), "{wgsl}");
    assert!(wgsl.contains("m == 901u"), "white: {wgsl}");
}
