use super::{custom, module, recipe, PLAIN};

fn bakes(code: &str) -> String {
    let baked = module(&recipe(vec![custom(code, &[])]));
    baked.unwrap_or_else(|e| panic!("{e}\n{code}")).0
}

fn running(body: &str) -> String {
    PLAIN.replace("return c;", body)
}

#[test]
fn a_local_may_be_named_like_the_function_that_gives_its_value() {
    let code = running("let material = material(); return c * material.roughness;");
    let wgsl = bakes(&code);
    assert!(wgsl.contains("let custom_0_material = material();"));
    bakes(&running(
        "var distance = distance(c.rgb, c.gbr); distance += 1.0; return c * distance;",
    ));
}

#[test]
fn a_parameter_shadows_a_function_in_its_own_function_alone() {
    let helper = "fn faded(distance: f32, mix: f32) -> f32 { return distance * mix; }\n";
    let body = "return mix(c, c * faded(distance(c.rgb, c.gbr), 0.5), 0.5);";
    bakes(&format!("{helper}{}", running(body)));
}

#[test]
fn a_name_ends_with_its_block_and_a_loops_with_its_body() {
    bakes(&running(
        "var a = 0.0;
        if (c.a > 0.5) { let step = 2.0; a += step; }
        for (var floor = 0; floor < 3; floor++) { let sin = sin(a); a += sin * f32(floor); }
        return c * floor(a) * step(a, 1.0) * sin(a);",
    ));
}

#[test]
fn a_helper_declared_below_is_still_the_author_s() {
    let wgsl = bakes(&format!(
        "{}\nfn noise(x: f32) -> f32 {{ let noise = x * SCALE; return noise; }}\nconst SCALE = 2.0;",
        running("return c * noise(c.a);")
    ));
    assert!(wgsl.contains("return custom_0_c * custom_0_noise(custom_0_c.a)"));
}
