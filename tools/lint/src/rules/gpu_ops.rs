use super::finding::Finding;
use super::scan::Scan;
use crate::code::bare_lines;
use crate::modules::module_path;

pub const RULE: &str = "gpu-ops";
const SCOPES: [&str; 6] = [
    "src/gpu/",
    "src/ibl/",
    "src/postfx/",
    "src/rays/",
    "src/render/",
    "src/uidraw/",
];
const HOMES: [&str; 2] = ["src/gpu/ops.rs", CACHE_HOME];
const CACHE_HOME: &str = "src/gpu/pipelines/cache/mod.rs";

const ROWS: &str = "the frame's GPU-call rows";
const WRITES: &str = "the camera stages' write check (`draw::graph::written`)";

const PIPELINES: &str =
    "the engine's pipeline cache (`gpu::pipelines::cache`), so every launch compiles it again";

const CALLS: [(&str, &str, &str); 14] = [
    (
        "create_render_pipeline",
        "cached_render_pipeline",
        PIPELINES,
    ),
    (
        "create_compute_pipeline",
        "cached_compute_pipeline",
        PIPELINES,
    ),
    ("begin_render_pass", "counted_render_pass", ROWS),
    ("begin_compute_pass", "counted_compute_pass", ROWS),
    ("submit", "counted_submit", ROWS),
    ("create_bind_group", "counted_bind_group", ROWS),
    ("create_texture", "counted_texture", ROWS),
    ("write_buffer", "counted_write_buffer", ROWS),
    (
        "write_texture",
        "counted_write_texture",
        "the staging bound, so its bytes pile up until a submit (`gpu::ops::Staging`)",
    ),
    (
        "copy_buffer_to_buffer",
        "counted_copy_buffer_to_buffer",
        WRITES,
    ),
    (
        "copy_texture_to_texture",
        "counted_copy_texture_to_texture",
        WRITES,
    ),
    (
        "copy_texture_to_buffer",
        "counted_copy_texture_to_buffer",
        WRITES,
    ),
    (
        "copy_buffer_to_texture",
        "counted_copy_buffer_to_texture",
        WRITES,
    ),
    ("clear_buffer", "counted_clear_buffer", WRITES),
];

fn home(missed: &str) -> &'static str {
    match missed == PIPELINES {
        true => "crate::gpu::pipelines::cache",
        false => "crate::gpu::ops",
    }
}

pub fn check_file(path: &str, source: &str, test: &[bool]) -> Vec<Finding> {
    let at = module_path(path);
    if !SCOPES.iter().any(|s| at.starts_with(s)) || HOMES.contains(&at.as_ref()) {
        return Vec::new();
    }
    let mut found = Vec::new();
    for (i, code) in bare_lines(source).iter().enumerate() {
        if test.get(i).copied().unwrap_or(false) {
            continue;
        }
        for (name, helper, missed) in CALLS {
            let forms = [format!(".{name}("), format!("::{name}(")];
            if let Some(raw) = forms.iter().find(|f| code.contains(f.as_str())) {
                found.push(Finding {
                    path: path.to_string(),
                    line: i + 1,
                    rule: RULE,
                    message: format!(
                        "`{raw}` goes past {missed}; call `.{helper}(` from `{}` instead \
                         (import its trait `as _`)",
                        home(missed)
                    ),
                });
            }
        }
    }
    found
}

pub fn run(scan: &Scan) -> Vec<Finding> {
    scan.each_file(|p, s| check_file(p, s, scan.test_lines(p)))
}

#[cfg(test)]
#[path = "gpu_ops_tests.rs"]
mod tests;
