//! The debug view modes: a file per row but `"Shaded"`, and a dispatch generated from the rows
//! (`crates/render/src/CLAUDE.md`, *Adding a debug view mode*).

use std::fmt::Write as _;

use rusty_core::view_mode::{added_source, snake, Row};

/// The module importing the dispatch.
pub const GATHER: &str = "forward/view_mode.wgsl";
/// One file per mode, nothing else.
pub const DIR: &str = "forward/view_modes";
/// The generated module's name in errors; no file.
pub const DISPATCH: &str = "forward/view_modes/dispatch.wgsl";

/// All rows but `"Shaded"` (id 0).
pub fn modes(rows: &[Row]) -> impl Iterator<Item = &Row> {
    rows.iter().filter(|row| row.id != 0)
}

pub fn file(row: &Row) -> String {
    format!("{DIR}/{}.wgsl", snake(row.name))
}

pub fn files(rows: &[Row]) -> Vec<String> {
    modes(rows).map(file).collect()
}

/// Each mode's `(path, source)`, then the dispatch's.
pub fn sources(base: &str, rows: &[Row]) -> Result<Vec<(String, String)>, String> {
    let mut out = Vec::new();
    for row in modes(rows) {
        let path = file(row);
        let source = match added_source(row.name) {
            Some(wgsl) => wgsl.to_owned(),
            None => super::read(base, &path)
                .map_err(|e| format!("view mode `{}` has a row but no file: {e}", row.name))?,
        };
        out.push((path, source));
    }
    out.push((DISPATCH.to_owned(), dispatch(rows)));
    Ok(out)
}

/// `output(m, v)` calls mode `m`'s `color`; `white(m)` is its row's `white`.
pub fn dispatch(rows: &[Row]) -> String {
    let mut s = String::from(
        "// Generated from `rusty_core::view_mode::VIEW_MODES` by\n\
         // `rusty_shadergen::compose::view_modes::dispatch`; no file on disk.\n\
         #define_import_path forward::view_modes::dispatch\n\n\
         #import forward::view_inputs::ViewInputs\n",
    );
    for row in modes(rows) {
        let _ = writeln!(s, "#import forward::view_modes::{}", snake(row.name));
    }
    s.push_str("\nfn output(m: u32, v: ViewInputs) -> vec3<f32> {\n");
    for row in modes(rows) {
        let _ = writeln!(
            s,
            "    if (m == {}u) {{\n        return {}::color(v);\n    }}",
            row.id,
            snake(row.name)
        );
    }
    s.push_str("    // A mode with no case: loud magenta.\n");
    s.push_str("    return vec3<f32>(1.0, 0.0, 1.0);\n}\n\n");
    let white: Vec<String> = modes(rows)
        .filter(|row| row.white)
        .map(|row| format!("m == {}u", row.id))
        .collect();
    let test = if white.is_empty() {
        "false".to_owned()
    } else {
        white.join(" || ")
    };
    let _ = write!(s, "fn white(m: u32) -> bool {{\n    return {test};\n}}\n");
    s
}

#[cfg(test)]
mod tests;
