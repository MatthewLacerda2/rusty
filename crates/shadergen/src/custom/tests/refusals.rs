use super::{custom, module, recipe, runnable, PLAIN};
use crate::bake_recipe;
use crate::engine_shader_dir;
use crate::recipe::BlockSel;

pub(super) fn refused(block: BlockSel) -> String {
    let name = block.code().unwrap_or("no code").to_owned();
    match module(&recipe(vec![runnable("tint"), block])) {
        Ok(_) => panic!("accepted: {name}"),
        Err(e) => {
            assert!(e.contains("block \"custom\" (blocks[1])"), "{name}: {e}");
            e
        }
    }
}

pub(super) fn holds(code: &str, wants: &[&str]) {
    let e = refused(custom(code, &[]));
    for want in wants {
        assert!(e.contains(want), "missing {want:?} for {code}: {e}");
    }
}

/// `body` starts the function's second line.
fn running(body: &str) -> String {
    PLAIN.replace("{ return c; }", &format!("{{\n    {body}\n}}"))
}

#[test]
fn code_that_does_not_compile_is_refused_at_its_own_line() {
    let deep = running("let a = 1.0;\n\n    return c * nothing;");
    holds(&deep, &["line 4", "nothing"]);
    holds(&running("return c.rgb;"), &["line 2"]);
    holds(&running("return c +;"), &["line 2"]);
    let helper = format!("/* a\nb */\nfn half(x: f32) -> f32 {{ return x * true; }}\n{PLAIN}");
    holds(&helper, &["line 3"]);
    holds(
        &running("let own = own_missing;\n    return c;"),
        &["`own_missing`"],
    );
    holds(
        &running("let d = 1.0;\n    return c * detail;"),
        &["line 3", "engine's"],
    );
    // The validator's own: the front end lets it through.
    let missing = "fn half(x: f32) -> f32 {\n    if (x > 0.0) {\n        return x;\n    }\n}\n";
    holds(&format!("{missing}{PLAIN}"), &["half"]);
}

#[test]
fn bindings_entry_points_and_whole_module_words_are_refused_by_line() {
    let own = "no bindings or entry points of its own";
    for line in [
        "@group(0) @binding(0) var<uniform> mine: vec4<f32>;",
        "@fragment fn fs_main() {}",
        "@compute @workgroup_size(1) fn run() {}",
        "var t: texture_2d<f32>;",
        "var<storage, read_write> all: array<f32>;",
        "var<workgroup> all: f32;",
    ] {
        holds(&format!("\n{line}\n{PLAIN}"), &["line 2", own]);
    }
    for (line, want) in [
        ("override size = 2;", "`override`"),
        ("enable f16;", "`enable`"),
        ("#import forward::lighting", "'#'"),
        ("const a = \"b\";", "'\"'"),
        ("const é = 1;", "'é'"),
        ("fn a() { let b = lighting::ambient(); }", "`mapping::`"),
        (
            "fn scene_behind(o: vec2f) -> vec3f { return vec3f(); }",
            "the engine's",
        ),
        ("} fn a() {", "closes nothing"),
        ("/* open", "never closed"),
    ] {
        holds(&format!("\n{line}\n{PLAIN}"), &["line 2", want]);
    }
}

#[test]
fn what_no_surface_block_reads_is_refused_by_name() {
    for (name, body) in [
        ("lighting", "return c * f32(lighting.num_dir_lights);"),
        ("t_shadow", "return c * f32(textureDimensions(t_shadow).x);"),
    ] {
        holds(&running(body), &[&format!("`{name}`"), "scene_behind"]);
    }
    let copy = "return c + textureLoad(t_opaque, vec2<i32>(0), 0);";
    holds(&running(copy), &["line 2", "t_opaque"]);
    let beside = format!("let b = scene_behind(vec2f());\n    {copy}");
    holds(&running(&beside), &["`t_opaque`"]);
}

#[test]
fn a_refused_bake_writes_no_file_and_code_belongs_to_custom_alone() {
    let out = rusty_test_support::temp::dir().join("rusty_custom_refused");
    let bake = |block| {
        bake_recipe(
            &recipe(vec![block]),
            engine_shader_dir(),
            out.to_str().unwrap(),
        )
    };
    assert!(bake(custom(&running("return none;"), &[])).is_err());
    assert!(!out.exists());
    let err = bake(runnable("tint").with_code(PLAIN))
        .unwrap_err()
        .to_string();
    assert!(err.contains("only `custom` takes `code`"), "{err}");
    let mut bare = runnable("custom");
    bare.params.clear();
    let err = bake(bare).unwrap_err().to_string();
    assert!(err.contains("it needs `code`"), "{err}");
}
