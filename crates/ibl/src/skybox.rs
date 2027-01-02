use super::sky_cube::Drawn;
use rusty_gpu::ops::CountedDevice as _;
use rusty_gpu::pipelines::cache::CachedDevice as _;
use rusty_gpu::pipelines::LazyPipeline;
use rusty_gpu::shaders::ShaderRegistry;
use rusty_gpu::textures::GpuTexture;
use rusty_gpu::DEPTH_FORMAT;
use wgpu::util::DeviceExt;

/// Bind group indices: camera + lighting, then the panorama texture.
const CAMERA: u32 = 0;
const SKY: u32 = 1;
/// A fade's third group: which sky it is.
const LAYER: u32 = 2;

struct SkyKind {
    label: &'static str,
    shader: wgpu::ShaderModule,
    layout: wgpu::PipelineLayout,
    blend: wgpu::BlendState,
}

/// The blend constant's share of the sky drawn, the rest what is there.
const SHARED: wgpu::BlendState = {
    let part = wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::Constant,
        dst_factor: wgpu::BlendFactor::OneMinusConstant,
        operation: wgpu::BlendOperation::Add,
    };
    wgpu::BlendState {
        color: part,
        alpha: part,
    }
};

/// The scene pass the sky is drawn in.
#[derive(Clone)]
pub struct SkyPass {
    pub colour: wgpu::TextureFormat,
    /// Of a position alone, as the box's corners are.
    pub vertices: [Option<wgpu::VertexBufferLayout<'static>>; 1],
    /// Its targets after the colour: the velocity, then the two SSR surfaces the sky leaves.
    pub targets: [wgpu::ColorTargetState; 3],
}

impl SkyKind {
    fn pipeline(
        &self,
        device: &wgpu::Device,
        pass: &SkyPass,
        (velocity, surface): (bool, bool),
    ) -> wgpu::RenderPipeline {
        let colour = Some(wgpu::ColorTargetState {
            format: pass.colour,
            blend: Some(self.blend),
            write_mask: wgpu::ColorWrites::ALL,
        });
        let [a, b, c] = pass.targets.each_ref().map(|t| Some(t.clone()));
        let targets = [colour, a, b, c];
        device.cached_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(self.label),
            layout: Some(&self.layout),
            vertex: wgpu::VertexState {
                module: &self.shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &pass.vertices,
            },
            fragment: Some(wgpu::FragmentState {
                module: &self.shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &targets[..1 + usize::from(velocity) + 2 * usize::from(surface)],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None, // Render the interior faces
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(false), // Don't write to depth buffer
                depth_compare: Some(rusty_gpu::depth::NEARER_OR_EQUAL),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        })
    }
}

fn box_layout(
    device: &wgpu::Device,
    label: &str,
    groups: &[&wgpu::BindGroupLayout],
) -> wgpu::PipelineLayout {
    device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(label),
        bind_group_layouts: &groups.iter().copied().map(Some).collect::<Vec<_>>(),
        immediate_size: 0,
    })
}

/// Colour alone, with velocity, with the surface targets too; and the layout of [`LAYER`].
fn fade_pipelines(
    device: &wgpu::Device,
    [camera_lighting, texture]: [&wgpu::BindGroupLayout; 2],
    pass: &SkyPass,
    registry: &mut ShaderRegistry,
) -> ([LazyPipeline; 3], wgpu::BindGroupLayout) {
    let uniform = rusty_gpu::layout_entries::uniform_entry(0, wgpu::ShaderStages::FRAGMENT);
    let layer = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Sky Fade"),
        entries: &[uniform],
    });
    let label = "Sky Fade Pipeline";
    let kind = std::sync::Arc::new(SkyKind {
        label,
        shader: registry.load(device, "sky/fade.wgsl", "Sky Fade Shader"),
        layout: box_layout(device, label, &[camera_lighting, texture, &layer]),
        blend: SHARED,
    });
    let pipelines = [(false, false), (true, false), (true, true)].map(|targets| {
        let (kind, pass) = (kind.clone(), pass.clone());
        LazyPipeline::new(device, move |device| kind.pipeline(device, &pass, targets))
    });
    (pipelines, layer)
}

#[derive(Clone, Copy)]
pub struct SkyTargets {
    pub velocity: bool,
    pub surface: bool,
}

pub struct SkyboxRenderer {
    pipeline: wgpu::RenderPipeline,
    gradient_pipeline: wgpu::RenderPipeline,
    velocity: [[LazyPipeline; 2]; 2],
    fade: [LazyPipeline; 3],
    fade_layout: wgpu::BindGroupLayout,
    vertex_buffer: wgpu::Buffer,
    index_buffer: wgpu::Buffer,
    num_indices: u32,
}

impl SkyboxRenderer {
    pub fn new(
        device: &wgpu::Device,
        [camera_lighting_layout, texture_layout]: [&wgpu::BindGroupLayout; 2],
        pass: &SkyPass,
        registry: &mut ShaderRegistry,
    ) -> Self {
        let panorama = SkyKind {
            label: "Skybox Pipeline",
            shader: registry.load(device, "skybox.wgsl", "Skybox Shader"),
            layout: box_layout(
                device,
                "Skybox Pipeline",
                &[camera_lighting_layout, texture_layout],
            ),
            blend: wgpu::BlendState::REPLACE,
        };
        let gradient = SkyKind {
            label: "Sky Gradient Pipeline",
            shader: registry.load(device, "sky_gradient.wgsl", "Sky Gradient Shader"),
            layout: box_layout(device, "Sky Gradient Pipeline", &[camera_lighting_layout]),
            blend: wgpu::BlendState::REPLACE,
        };
        let pipeline = panorama.pipeline(device, pass, (false, false));
        let gradient_pipeline = gradient.pipeline(device, pass, (false, false));
        let kinds = std::sync::Arc::new([panorama, gradient]);
        let velocity = [false, true].map(|surface| {
            [0, 1].map(|kind| {
                let (kinds, pass) = (kinds.clone(), pass.clone());
                LazyPipeline::new(device, move |device| {
                    kinds[kind].pipeline(device, &pass, (true, surface))
                })
            })
        });
        let layouts = [camera_lighting_layout, texture_layout];
        let (fade, fade_layout) = fade_pipelines(device, layouts, pass, registry);
        let (vertex_buffer, index_buffer, num_indices) = Self::create_box_buffers(device);

        Self {
            pipeline,
            gradient_pipeline,
            velocity,
            fade,
            fade_layout,
            vertex_buffer,
            index_buffer,
            num_indices,
        }
    }

    pub fn lazy_pipelines(&self) -> impl Iterator<Item = &LazyPipeline> {
        self.velocity.iter().flatten().chain(&self.fade)
    }

    fn create_box_buffers(device: &wgpu::Device) -> (wgpu::Buffer, wgpu::Buffer, u32) {
        let (vertices, indices) = rusty_components::mesh::primitives::generate_box(2.0, 2.0, 2.0);
        let positions: Vec<[f32; 3]> = vertices.iter().map(|v| v.position).collect();
        let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Skybox Vertex Buffer"),
            contents: bytemuck::cast_slice(&positions),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Skybox Index Buffer"),
            contents: bytemuck::cast_slice(&indices),
            usage: wgpu::BufferUsages::INDEX,
        });
        (vertex_buffer, index_buffer, indices.len() as u32)
    }

    pub fn draw<'a>(
        &'a self,
        render_pass: &mut wgpu::RenderPass<'a>,
        camera_lighting_bind_group: &'a wgpu::BindGroup,
        skybox_texture: &'a GpuTexture,
        targets: SkyTargets,
    ) {
        let pipeline = self.pick(&self.pipeline, 0, targets);
        render_pass.set_pipeline(pipeline);
        render_pass.set_bind_group(CAMERA, camera_lighting_bind_group, &[]);
        render_pass.set_bind_group(SKY, &skybox_texture.bind_group, &[]);
        self.draw_box(render_pass);
    }

    pub fn fade_group(&self, device: &wgpu::Device, buffer: &wgpu::Buffer) -> wgpu::BindGroup {
        device.counted_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Sky Fade"),
            layout: &self.fade_layout,
            entries: &[rusty_gpu::bind_entry(0, buffer.as_entire_binding())],
        })
    }

    pub fn draw_fade<'a>(
        &'a self,
        render_pass: &mut wgpu::RenderPass<'a>,
        globals: &'a wgpu::BindGroup,
        skies: impl Iterator<Item = Drawn<'a>>,
        targets: SkyTargets,
    ) {
        let targets = usize::from(targets.velocity) * (1 + usize::from(targets.surface));
        render_pass.set_pipeline(self.fade[targets].get());
        render_pass.set_bind_group(CAMERA, globals, &[]);
        for sky in skies {
            let share = f64::from(sky.share);
            render_pass.set_blend_constant(wgpu::Color {
                r: share,
                g: share,
                b: share,
                a: share,
            });
            render_pass.set_bind_group(SKY, &sky.texture.bind_group, &[]);
            render_pass.set_bind_group(LAYER, sky.group, &[]);
            self.draw_box(render_pass);
        }
    }

    fn pick<'a>(
        &'a self,
        colour_only: &'a wgpu::RenderPipeline,
        kind: usize,
        targets: SkyTargets,
    ) -> &'a wgpu::RenderPipeline {
        match targets {
            SkyTargets {
                velocity: false, ..
            } => colour_only,
            SkyTargets { surface, .. } => self.velocity[usize::from(surface)][kind].get(),
        }
    }

    pub fn draw_gradient<'a>(
        &'a self,
        render_pass: &mut wgpu::RenderPass<'a>,
        camera_lighting_bind_group: &'a wgpu::BindGroup,
        targets: SkyTargets,
    ) {
        let pipeline = self.pick(&self.gradient_pipeline, 1, targets);
        render_pass.set_pipeline(pipeline);
        render_pass.set_bind_group(CAMERA, camera_lighting_bind_group, &[]);
        self.draw_box(render_pass);
    }

    fn draw_box<'a>(&'a self, render_pass: &mut wgpu::RenderPass<'a>) {
        render_pass.set_vertex_buffer(0, self.vertex_buffer.slice(..));
        render_pass.set_index_buffer(self.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
        render_pass.draw_indexed(0..self.num_indices, 0, 0..1);
    }
}
