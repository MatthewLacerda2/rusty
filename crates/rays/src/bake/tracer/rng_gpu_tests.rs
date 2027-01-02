//! `rt::bake_rng` draws the CPU's `lightmap::rng::Rng` stream bit for bit.

use crate::bake::device::device_or_skip;
use rusty_lighting::lightmap::{rng_floats, stream_seeds};

const PROBE: &str = "
#import rt::bake_rng::{bake_rng, bake_next}
@group(0) @binding(0) var<storage, read_write> out: array<vec4<f32>>;
@compute @workgroup_size(1)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.y * 64u + id.x;
    var s = bake_rng(SEED, i / 16u, (i % 16u) * 7919u + 3u);
    out[i] = vec4<f32>(bake_next(&s), bake_next(&s), bake_next(&s), bake_next(&s));
}
";

#[test]
fn gpu_the_bake_rng_draws_what_the_cpu_rng_draws() {
    let Some(r) = device_or_skip() else {
        return;
    };
    let seed = stream_seeds(0x1234_5678_9abc_def0).direct;
    let base = rusty_shadergen::engine_shader_dir();
    let mut composer = rusty_shadergen::compose::composer_with_common(base).unwrap();
    let words = format!("vec2<u32>({}u, {}u)", seed as u32, (seed >> 32) as u32);
    let source = format!("const SEED: vec2<u32> = {words};\n{PROBE}");
    let module = rusty_shadergen::compose::compose(&mut composer, &source, "rng_probe").unwrap();
    let source = wgpu::ShaderSource::Naga(std::borrow::Cow::Owned(module));
    let out = rusty_gpu::test_gpu::run_probe(&r.device, &r.queue, source);
    for (i, got) in out.iter().enumerate().take(128) {
        let (mesh, texel) = (i as u64 / 16, (i as u64 % 16) * 7919 + 3);
        let want = rng_floats(seed, mesh, texel, 4);
        let bits = |v: &[f32]| v.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
        assert_eq!(bits(got), bits(&want), "mesh {mesh}, texel {texel}");
    }
}
