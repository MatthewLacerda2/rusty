use rusty_shadergen::compose;

use crate::test_gpu::{headless_or_skip, run_probe};

/// Every payload a whole level packs to, then one share between two levels under every dither.
/// `BESIDE`: with the surface cache, whose format tells a lightmap's pixels too.
const PROBE: &str = "
#import lighting::ssil_alpha::{BESIDE_TOP, Bounced, RESPONSE_TOP, SHARE_TOP, pack, unpack, value_of}
@group(0) @binding(0) var<storage, read_write> out: array<vec4<f32>>;
@compute @workgroup_size(1)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.y * 64u + id.x;
    let at = vec2<f32>(id.xy) + 0.5;
    if (i >= 64u) {
        let b = unpack(pack(Bounced(0.3, vec3<f32>(0.3, 0.02, 0.0), 1.0), BESIDE, at), BESIDE);
        out[i] = vec4<f32>(b.share, b.response);
        return;
    }
    var wrong = 0.0;
    var inexact = 0.0;
    let levels = u32(select(SHARE_TOP, BESIDE_TOP, BESIDE)) + 1u;
    let kinds = select(1u, 2u, BESIDE);
    for (var k = i; k < levels * kinds * 4096u; k = k + 64u) {
        let c = vec3<u32>(k >> 8u, k >> 4u, k) & vec3<u32>(15u);
        let share = value_of((k >> 12u) % levels, select(SHARE_TOP, BESIDE_TOP, BESIDE));
        let paged = f32(k / 4096u >= levels);
        let response = vec3<f32>(value_of(c.r, RESPONSE_TOP), value_of(c.g, RESPONSE_TOP), value_of(c.b, RESPONSE_TOP));
        // Clear of the rounding a level's own square meets.
        let lifted = select(response + 1e-5, response, response == vec3<f32>(0.0));
        let a = pack(Bounced(select(share + 1e-5, 0.0, share == 0.0), lifted, paged), BESIDE, vec2<f32>(3.5, 2.5));
        let b = unpack(a, BESIDE);
        wrong += f32(b.paged != paged || abs(b.share - share) > 1e-6 || any(abs(b.response - response) > vec3<f32>(1e-6)));
        let bits = bitcast<u32>(a);
        let exponent = (bits >> 23u) & 0xffu;
        inexact += f32((bits & 0x1fffu) != 0u || exponent < 113u || exponent > 142u);
    }
    out[i] = vec4<f32>(wrong, inexact, 0.0, 0.0);
}
";

#[test]
fn gpu_the_share_and_response_come_back_from_one_f16() {
    let Some(r) = headless_or_skip(8, 8) else {
        return;
    };
    for beside in [false, true] {
        comes_back(&r, beside);
    }
}

fn comes_back(r: &crate::Renderer, beside: bool) {
    let base = rusty_shadergen::engine_shader_dir();
    let mut composer = compose::composer_with_common(base).unwrap();
    let probe = format!("{PROBE}const BESIDE: bool = {beside};");
    let module = compose::compose(&mut composer, &probe, "ssil_probe").unwrap();
    let source = wgpu::ShaderSource::Naga(std::borrow::Cow::Owned(module));
    let out = run_probe(&r.device, &r.queue, source);
    let (levels, dithered) = out[..128].split_at(64);
    let wrong: f32 = levels.iter().map(|o| o[0]).sum();
    let inexact: f32 = levels.iter().map(|o| o[1]).sum();
    assert_eq!((wrong, inexact), (0.0, 0.0), "of every payload, {beside}");

    let n = dithered.len() as f32;
    let mean = |c: usize| dithered.iter().map(|o| o[c]).sum::<f32>() / n;
    let means = [0, 1, 2].map(mean);
    eprintln!("[ssil] 0.3, 0.3 and 0.02 dithered over {n} pixels average {means:?}, {beside}");
    for (mean, want) in means.into_iter().zip([0.3, 0.3, 0.02]) {
        // Measured on lavapipe.
        assert!((mean - want).abs() < want * 0.1, "{mean}, not {want}");
    }
    assert!(dithered.iter().all(|o| o[3] == 0.0), "black stays black");
}
