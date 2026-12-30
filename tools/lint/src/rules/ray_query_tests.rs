use super::{check, HOME};

const ASKS: &str = "fn f() {\n    var q: ray_query;\n    rayQueryInitialize(&q, top, desc);\n    let at = getCommittedHitVertexPositions(&q);\n}\n";

#[test]
fn flags_each_call_in_any_other_shader() {
    let lines: Vec<_> = check("engine/shaders/rt/shade.wgsl", ASKS)
        .iter()
        .map(|f| f.line)
        .collect();
    assert_eq!(lines, [3, 4]);
}

#[test]
fn passes_the_module_its_callers_and_comments() {
    assert!(check(HOME, ASKS).is_empty());
    let traces = "#import rt::trace::trace_any\nlet lit = !trace_any(p, d, 1.0);\n";
    assert!(check("engine/shaders/a.wgsl", traces).is_empty());
    let note = "// as rayQueryProceed(&q) does\nlet y = 1;\n";
    assert!(check("engine/shaders/a.wgsl", note).is_empty());
}
