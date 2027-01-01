use glam::Vec3;
use rusty_shadergen::compose;

use super::VERTICES;
use crate::gpu::ops::CountedEncoder as _;
use crate::gpu::pipelines::cache::CachedDevice as _;
use crate::{readback, MeshId, Renderer};
use rusty_components::mesh::Vertex;

/// A pixel a vertex, holding what `unpacked` gives it.
const PROBE: &str = "
#import forward::vertex::{PackedVertex, unpacked}
struct Out {
    @builtin(position) at: vec4<f32>,
    @location(0) @interpolate(flat) normal: vec4<f32>,
    @location(1) @interpolate(flat) tangent: vec4<f32>,
};
@vertex fn vs(packed: PackedVertex) -> Out {
    let v = unpacked(packed);
    let x = (f32(v.index) + 0.5) / v.position.x * 2.0 - 1.0;
    return Out(vec4<f32>(x, 0.0, 0.5, 1.0), vec4<f32>(v.normal, v.color.x), v.tangent);
}
struct Texels { @location(0) normal: vec4<f32>, @location(1) tangent: vec4<f32> };
@fragment fn fs(in: Out) -> Texels { return Texels(in.normal, in.tangent); }
";

const FLOATS: wgpu::TextureFormat = wgpu::TextureFormat::Rgba32Float;

fn target(r: &Renderer, width: u32) -> wgpu::Texture {
    r.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Decoded Vertices"),
        size: wgpu::Extent3d {
            width,
            height: 1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FLOATS,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    })
}

fn probe(r: &Renderer) -> wgpu::RenderPipeline {
    let mut composer = compose::composer_with_common(rusty_shadergen::engine_shader_dir()).unwrap();
    let module = compose::compose(&mut composer, PROBE, "probe.wgsl").unwrap();
    let module = (r.device).create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("Vertex Decode Probe"),
        source: wgpu::ShaderSource::Naga(std::borrow::Cow::Owned(module)),
    });
    r.device
        .cached_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Vertex Decode Probe"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &VERTICES,
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(FLOATS.into()), Some(FLOATS.into())],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::PointList,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        })
}

/// Each vertex's normal (its colour's red after it) and tangent, as a vertex stage has them.
fn decoded(r: &mut Renderer, vertices: &[Vertex]) -> [Vec<[f32; 4]>; 2] {
    let (id, count) = (MeshId("Decoded".into()), vertices.len() as u32);
    let indices: Vec<u32> = (0..count).collect();
    r.update_gpu_mesh(id.clone(), Default::default(), vertices, &indices);
    let (pipeline, targets) = (probe(r), [target(r, count), target(r, count)]);
    let views = targets
        .each_ref()
        .map(|t| t.create_view(&Default::default()));
    let attachments = views.each_ref().map(|view| {
        Some(wgpu::RenderPassColorAttachment {
            depth_slice: None,
            view,
            resolve_target: None,
            ops: wgpu::Operations::default(),
        })
    });
    let mut encoder = r.device.create_command_encoder(&Default::default());
    let mut pass = encoder.counted_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("Vertex Decode Probe"),
        color_attachments: &attachments,
        ..Default::default()
    });
    pass.set_pipeline(&pipeline);
    r.gpu_meshes[&id].bind(&mut pass);
    pass.draw_indexed(0..count, 0, 0..1);
    drop(pass);
    r.queue.submit([encoder.finish()]);
    targets.map(|t| {
        let bytes = readback::read_texture_bytes(&r.device, &r.queue, &t, (count, 1), 16);
        bytemuck::pod_collect_to_vec(&bytes)
    })
}

#[test]
fn gpu_a_vertex_stage_reads_back_the_normals_and_tangents_packed() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(8, 8) else {
        return;
    };
    let directions = super::pack::tests::directions();
    let count = (2 * directions.len()) as f32;
    let vertex = |d: &Vec3, hand: f32| Vertex {
        tangent: d.extend(hand).to_array(),
        ..Vertex::new(Vec3::splat(count), *d, [0.0; 2]).with_color([51, 0, 0, 0])
    };
    let both = directions
        .iter()
        .flat_map(|d| [vertex(d, 1.0), vertex(d, -1.0)]);
    let vertices: Vec<Vertex> = both.collect();
    let [normals, tangents] = decoded(&mut r, &vertices);
    for ((v, n), t) in vertices.iter().zip(&normals).zip(&tangents) {
        let (d, [x, y, z, red]) = (Vec3::from(v.normal), *n);
        // The formats' steps, with room for the normalize.
        assert!(Vec3::new(x, y, z).distance(d) < 2e-4, "{d} came back {n:?}");
        let axis = d.abs().max_element() == 1.0;
        let off = Vec3::new(t[0], t[1], t[2]).distance(d);
        assert!(off < if axis { 1e-5 } else { 3e-3 }, "{d}: {t:?}");
        assert_eq!(t[3], v.tangent[3], "{d}'s handedness");
        assert!((red - 0.2).abs() < 1e-3, "a colour beside them: {red}");
    }
}
