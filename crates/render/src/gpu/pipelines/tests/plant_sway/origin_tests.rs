use rusty_core::settings::origin::ORIGIN_STEP;
use rusty_shadergen::blocks::find;
use rusty_shadergen::recipe::PassKind;

/// Per plant: how far its top leans where it stands, and after two shifts of the floating origin.
const PROBE: &str = "
struct SurfaceVertex { position: vec3<f32>, normal: vec3<f32>, tangent: vec3<f32>, to_world: mat4x4<f32> };
@group(0) @binding(0) var<storage, read_write> out: array<vec4<f32>>;
fn lean(root: vec3<f32>, time: f32) -> f32 {
    let top = SurfaceVertex(root + vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(0.0, 0.0, 1.0), vec3<f32>(1.0, 0.0, 0.0), mat4x4<f32>(vec4<f32>(1.0, 0.0, 0.0, 0.0), vec4<f32>(0.0, 1.0, 0.0, 0.0), vec4<f32>(0.0, 0.0, 1.0, 0.0), vec4<f32>(root, 1.0)));
    return vtx_plant_sway(top, time, 1.0, 0.3, vec2<f32>(0.0, 1.0)).position.z - root.z;
}
@compute @workgroup_size(1)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let root = vec3<f32>(f32(id.x) * 0.75 - 20.0, 0.0, f32(id.y) * 1.25 + 3.0);
    let time = f32(id.x + id.y) * 0.21;
    let x = lean(root - vec3<f32>(4.0 * STEP, 0.0, 0.0), time);
    let z = lean(root + vec3<f32>(0.0, 0.0, STEP), time);
    let i = (id.y * 64u + id.x) * 2u;
    out[i] = vec4<f32>(lean(root, time), x, z, 0.0);
}
";

#[test]
fn gpu_a_floating_origin_shift_leaves_every_plant_in_its_pose() {
    let Some(r) = crate::motion::gpu_fixture::renderer() else {
        return;
    };
    let helper = find(PassKind::Surface, "plant_sway").unwrap().helper;
    let source = format!("const STEP: f32 = {ORIGIN_STEP:?};\n{helper}\n{PROBE}");
    let out =
        crate::test_gpu::run_probe(&r.device, &r.queue, wgpu::ShaderSource::Wgsl(source.into()));
    let leans: Vec<_> = out.iter().step_by(2).collect();
    let most = leans.iter().map(|l| l[0].abs()).fold(0.0, f32::max);
    assert!(most > 0.9, "control: they lean, {most}");
    for [here, x, z, _] in leans {
        let apart = (here - x).abs().max((here - z).abs());
        // Float rounding of a position a few kilometres out.
        assert!(apart < 5e-3, "{here} m before, {x} and {z} after");
    }
}
