use super::sizes;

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
