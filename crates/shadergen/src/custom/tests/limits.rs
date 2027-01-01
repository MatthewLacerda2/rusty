use super::{custom, module, recipe, PLAIN};

fn verdict(code: String) -> Result<(), String> {
    module(&recipe(vec![custom(&code, &[])])).map(|_| ())
}

fn returning(value: &str) -> String {
    PLAIN.replace("return c;", &format!("return c * ({value});"))
}

#[test]
fn code_at_the_limits_compiles_on_a_small_stack() {
    let calls = (1..250).fold("fn a0() -> f32 { return 1.0; }".to_owned(), |code, i| {
        format!("{code}\nfn a{i}() -> f32 {{ return a{}(); }}", i - 1)
    });
    let ifs = "if (c.x > 0.0) { } else ".repeat(64);
    let cases = [
        returning(&("1.0".to_owned() + &"+x".repeat(245))).replace("{ r", "{ let x = c.x; r"),
        returning(&format!("{}1.0{}", "(".repeat(44), ")".repeat(44))),
        returning(&format!("{}c.x", "- ".repeat(200))),
        format!("{calls}\n{}", returning("a249()")),
        PLAIN.replace("return c;", &format!("{ifs}{{ }} return c;")),
        PLAIN.replace(
            "return c;",
            "var a: array<f32, 2000>; a[0] = 1.0; return c * a[0];",
        ),
    ];
    for code in cases {
        let run = move || verdict(code.clone()).map_err(|e| (e, code));
        let small = std::thread::Builder::new().stack_size(2 << 20);
        let done = small.spawn(run).unwrap().join().unwrap();
        // The front end's own limits may be the lower ones.
        if let Err((why, code)) = done {
            assert!(
                why.contains("limit"),
                "{why}: {}",
                &code[..200.min(code.len())]
            );
        }
    }
}

#[test]
fn code_past_a_limit_is_refused_and_never_compiled() {
    let decls: String = (0..300).map(|i| format!("const a{i} = {i};\n")).collect();
    let ifs = "if (c.x > 0.0) { } else ".repeat(70);
    for (code, want) in [
        (
            returning(&("1.0".to_owned() + &"+1.0".repeat(9000))),
            "expression longer",
        ),
        (
            returning(&format!("{}1.0{}", "(".repeat(9000), ")".repeat(9000))),
            "nested deeper",
        ),
        (format!("{decls}{PLAIN}"), "more declarations"),
        (
            PLAIN.replace("return c;", &format!("{ifs}{{ }} return c;")),
            "`else if`s",
        ),
        (format!("{PLAIN}//{}", " ".repeat(70_000)), "over 64 KiB"),
    ] {
        let err = verdict(code).unwrap_err();
        assert!(err.contains(want), "{want}: {err}");
    }
}

#[test]
fn memory_past_wgsl_s_limit_is_refused() {
    let local = "var a: array<f32, 100000000>; a[0] = 1.0; return c * a[i32(c.x)];";
    let big = "const BIG = array<f32, 100000000>();\n";
    for code in [
        PLAIN.replace("return c;", local),
        format!(
            "var<private> all: array<vec4f, 1000000>;\n{}",
            returning("all[1].x")
        ),
        format!("{big}{}", returning("BIG[i32(c.x)]")),
    ] {
        let err = verdict(code).unwrap_err();
        assert!(err.contains("8192 bytes"), "{err}");
    }
}
