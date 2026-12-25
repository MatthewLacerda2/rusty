//! `forward::sun_shadow::box_shadow`'s nine taps against the 25 they stand for.

mod draws;

use super::ShadowRenderer;
use draws::{draw, pipeline, target};

const MAP: u32 = 16;
const OUT: u32 = 64;

/// `depth` fills a map with noise; `both` writes the nine taps in red and the 25 in green, up to
/// the map's edges.
const SHADER: &str = "
@group(0) @binding(0) var map: texture_depth_2d_array;
@group(0) @binding(1) var s: sampler_comparison;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return vec4<f32>(f32(i & 1u) * 4.0 - 1.0, f32(i >> 1u) * 4.0 - 1.0, 0.0, 1.0);
}

@fragment
fn depth(@builtin(position) p: vec4<f32>) -> @builtin(frag_depth) f32 {
    return fract(sin(dot(floor(p.xy), vec2<f32>(12.9898, 78.233))) * 437.5453);
}

@fragment
fn both(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = p.xy / 64.0;
    var lit = 0.0;
    for (var x = -2; x <= 2; x++) {
        for (var y = -2; y <= 2; y++) {
            let tap = uv + vec2<f32>(f32(x), f32(y)) / 16.0;
            lit += textureSampleCompareLevel(map, s, tap, 0, 0.5);
        }
    }
    return vec4<f32>(box_shadow(map, s, uv, 0, 0.5), lit / 25.0, 0.0, 1.0);
}
";

/// The kernel alone, without its module's bindings.
fn kernel() -> String {
    let dir = rusty_shadergen::engine_shader_dir();
    let module = std::fs::read_to_string(format!("{dir}/forward/sun_shadow.wgsl")).unwrap();
    let from = module.find("struct BoxAxis").expect("the kernel");
    let to = module.find("const NORMAL_OFFSET_TEXELS").expect("its end");
    module[from..to].to_string()
}

#[test]
fn gpu_nine_taps_read_what_the_box_of_25_reads() {
    let Some(r) = crate::test_gpu::headless_or_skip(OUT, OUT) else {
        return;
    };
    let device = &r.device;
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: None,
        source: wgpu::ShaderSource::Wgsl((SHADER.to_string() + &kernel()).into()),
    });
    let map = target(device, MAP, wgpu::TextureFormat::Depth32Float);
    let out = target(device, OUT, wgpu::TextureFormat::Rgba8Unorm);
    let [fill, read] = [("depth", false), ("both", true)].map(|p| pipeline(device, &module, p));
    let layers = map.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    });
    let sampler = ShadowRenderer::create_sampler(device);
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &read.get_bind_group_layout(0),
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&layers),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(&sampler),
            },
        ],
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    draw(&mut encoder, &fill, (&map, None));
    draw(&mut encoder, &read, (&out, Some(&group)));
    r.queue.submit([encoder.finish()]);
    let px = crate::readback::read_texture_rgba8(device, &r.queue, &out, OUT, OUT);
    let (mut least, mut most, mut off) = (255, 0, 0);
    for p in px.chunks_exact(4) {
        (least, most) = (least.min(p[1]), most.max(p[1]));
        off = off.max(p[0].abs_diff(p[1]));
    }
    eprintln!("[sun shadow] 25 taps read {least} to {most}, nine at most {off} from them");
    assert!(most - least > 60, "control: the map is noise");
    // 1 on lavapipe. A GPU's filter holds 8 bits of a tap's place between two texels.
    assert!(off <= 2, "{off} apart");
}
