use super::refusals::{holds, refused};
use super::{custom, module, recipe, PLAIN};
use crate::recipe::ParamValue;

#[test]
fn a_missing_or_misshapen_function_is_refused_with_the_one_to_write() {
    let want = "fn custom(c: vec4<f32>, in: VertexOutput) -> vec4<f32>";
    holds("", &["no `custom` function", want]);
    holds("fn customs() {}", &["no `custom` function", want]);
    holds("\nfn custom() {}", &["line 2", want]);
    for (from, to) in [
        ("-> vec4<f32>", "-> vec3<f32>"),
        ("c: vec4<f32>", "c: vec3<f32>"),
        ("in: VertexOutput", "in: f32"),
        (", in: VertexOutput", ""),
    ] {
        holds(&PLAIN.replace(from, to), &["line 1", want]);
    }
    let short = PLAIN.replace("vec4<f32>", "vec4f");
    module(&recipe(vec![custom(&short, &[])])).expect("WGSL's short names are the same types");
}

#[test]
fn params_are_the_recipe_s_and_the_function_takes_each_by_name() {
    let taking = |p: &str| PLAIN.replace("VertexOutput)", &format!("VertexOutput, {p})"));
    let one = [("glow", ParamValue::Scalar(1.0))];
    let cases = [
        (taking("glo: f32"), "no param `glo`"),
        (taking("glow: vec2<f32>"), "param `glow` is a `f32`"),
        (taking("glow: f32, glow: f32"), "twice"),
        (PLAIN.to_owned(), "does not take the param `glow`"),
    ];
    for (code, want) in cases {
        let e = refused(custom(&code, &one));
        assert!(
            e.contains(want) && e.contains("glow: f32) -> vec4<f32>"),
            "{e}"
        );
    }
    for value in [
        ParamValue::Vector(vec![]),
        ParamValue::Vector(vec![1.0]),
        ParamValue::Vector(vec![1.0; 5]),
        ParamValue::Name("red".into()),
        ParamValue::Scalar(f32::NAN),
        ParamValue::Vector(vec![0.0, f32::INFINITY]),
    ] {
        let e = refused(custom(&taking("glow: f32"), &[("glow", value)]));
        assert!(e.contains("\"glow\""), "{e}");
    }
}
