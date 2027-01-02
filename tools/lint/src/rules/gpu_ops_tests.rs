use super::RULE;
use crate::rules::{allowed, test_code::test_lines, Finding};

fn check_file(path: &str, src: &str) -> Vec<Finding> {
    super::check_file(path, src, &test_lines(path, src, false))
}

const PASS: &str = "    let p = encoder.begin_render_pass(&desc);\n";

#[test]
fn a_raw_call_in_a_render_module_is_flagged_naming_its_helper() {
    let found = check_file(
        "crates/render/src/passes/a.rs",
        &format!("fn f() {{\n{PASS}}}\n"),
    );
    assert_eq!(found.len(), 1);
    assert_eq!((found[0].rule, found[0].line), (RULE, 2));
    assert!(found[0].message.contains("counted_render_pass"));
    let all = "q.submit(x);\nq.write_buffer(b, 0, d);\nd.create_bind_group(&g);\nd.create_texture(&t);\ne.begin_compute_pass(&c);\n";
    assert_eq!(check_file("crates/render/src/lib.rs", all).len(), 5);
    assert_eq!(check_file("crates/gpu/src/fullscreen.rs", all).len(), 5);
    for crate_ in ["ibl", "postfx", "rays", "uidraw"] {
        let file = format!("crates/{crate_}/src/draw.rs");
        assert_eq!(check_file(&file, all).len(), 5);
    }
    let texture = check_file(
        "crates/render/src/gpu/lightmaps/upload.rs",
        "q.write_texture(to, d, l, s);\n",
    );
    assert_eq!(texture.len(), 1);
    assert!(texture[0].message.contains("counted_write_texture"));
    let copies = "e.copy_buffer_to_buffer(a, 0, b, 0, n);\ne.copy_texture_to_texture(f, t, s);\ne.copy_texture_to_buffer(f, t, s);\ne.clear_buffer(b, 0, None);\ne.copy_buffer_to_texture(f, t, s);\n";
    let found = check_file("crates/render/src/passes/a.rs", copies);
    assert_eq!(found.len(), 5, "{found:?}");
    assert!(
        found[0].message.contains("write check"),
        "{}",
        found[0].message
    );
}

#[test]
fn a_pipeline_made_past_the_engines_cache_is_flagged() {
    let raw = "d.create_render_pipeline(&p);\nwgpu::Device::create_compute_pipeline(d, &p);\n";
    let found = check_file("crates/render/src/passes/a.rs", raw);
    assert_eq!(found.len(), 2, "{found:?}");
    let said = &found[0].message;
    assert!(said.contains("cached_render_pipeline") && said.contains("pipelines::cache"));
    assert!(check_file("crates/gpu/src/pipelines/cache/mod.rs", raw).is_empty());
    let cached = "d.cached_render_pipeline(&p);\nd.cached_compute_pipeline(&p);\n";
    assert!(check_file("crates/render/src/passes/a.rs", cached).is_empty());
}

#[test]
fn a_path_form_call_is_flagged_too() {
    let path = "wgpu::Queue::submit(&q, x);\nwgpu::Device::create_bind_group(d, &desc);\n";
    let found = check_file("crates/render/src/passes/a.rs", path);
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(found[0].message.contains("`::submit(`"));
    assert!(found[1].message.contains("counted_bind_group"));
}

#[test]
fn the_helpers_tests_comments_and_other_crates_pass() {
    assert!(check_file("crates/gpu/src/ops.rs", PASS).is_empty());
    assert!(check_file("crates/render/src/passes/a_tests.rs", PASS).is_empty());
    let gated = format!("#[cfg(test)]\nfn t() {{\n{PASS}}}\nfn g() {{}}\n");
    assert!(check_file("crates/render/src/passes/a.rs", &gated).is_empty());
    let doc = "/// a raw `encoder.begin_render_pass(` is counted nowhere\nlet s = \".submit(\";\n";
    assert!(check_file("crates/render/src/passes/a.rs", doc).is_empty());
    assert!(check_file("crates/shell/src/editor/paint.rs", PASS).is_empty());
    let counted = "    let p = encoder.counted_render_pass(&desc);\nq.counted_submit(x);\nq.counted_write_texture(s, to, d, l, z);\ne.counted_clear_buffer(b, 0, None);\ne.counted_copy_texture_to_texture(f, t, s);\ne.counted_copy_buffer_to_texture(f, t, s);\n";
    assert!(check_file("crates/render/src/passes/a.rs", counted).is_empty());
    let custom = "ring.resolve_frame(device, queue);\nself.submit_copy(x);\n";
    assert!(check_file("crates/render/src/passes/a.rs", custom).is_empty());
}

#[test]
fn a_reasoned_allow_excuses_a_raw_call() {
    let src = format!("// lint: allow(gpu-ops) a probe timed outside any frame\n{PASS}");
    let found = check_file("crates/render/src/timing/clock.rs", &src);
    assert!(allowed(&src, found[0].line, RULE));
}
