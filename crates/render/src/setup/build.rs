use crate::clusters::ClusterBuffers;
use crate::decals::DecalBuffers;
use crate::draw::camera::buffer::CameraBuffer;
use crate::draw::{ball_pipeline, NavMeshGizmo};
use crate::gpu::global_group::GlobalGroup;
use crate::gpu::lightmaps::Lightmaps;
use crate::gpu::mesh::POSITIONS;
use crate::gpu::pipelines::velocity_target;
use crate::gpu::shaders::ShaderRegistry;
use crate::gpu::{bind_layouts, ops::Writes, pipelines};
use crate::ibl::reflection_probes::ProbeArray;
use crate::ibl::sky_cube::SkyReflection;
use crate::passes::outline::OutlinePasses;
use crate::passes::transparent::OpaqueCopyPass;
use crate::postfx::effects::ssr::surface;
use crate::postfx::effects::volumetric_fog::SharedVolume;
use crate::postfx::{effects, grade::GradeBake, HDR_FORMAT};
use crate::setup::shadow_system::{create_shadow_system, ShadowSystem};
use crate::setup::textures::{create_textures, Textures};
use crate::{ibl::skybox, passes::ssao};
use crate::{LightingUniform, OFFSCREEN_FORMAT};
use rusty_core::settings::quality::QualityValues;

/// Camera + lighting uniform buffers and the group(0) bind group.
pub(crate) struct GlobalBindings {
    pub camera_buffer: CameraBuffer,
    pub lighting_buffer: wgpu::Buffer,
    pub global_bind_group: wgpu::BindGroup,
    pub clusters: ClusterBuffers,
    pub decals: DecalBuffers,
    pub lightmaps: Lightmaps,
    pub reflection_probes: ProbeArray,
    pub sky_reflection: SkyReflection,
    pub sky_blend: crate::ibl::sky_cube::Blend,
    pub fog_volume: SharedVolume,
    /// The sampler group 0 reads its cubes, lightmap pages and fog volume through.
    pub linear_clamp: wgpu::Sampler,
}

pub(crate) struct ForwardPasses {
    pub render_pipeline: pipelines::FacedPipeline,
    pub velocity_pipeline: pipelines::VelocityPipelines,
    pub primed_pipelines: pipelines::PrimedPipelines,
    pub ssil_pipelines: pipelines::SsilPipelines,
    pub transparent_pipelines: pipelines::TransparentPipelines,
    pub depth_postpass_pipelines: pipelines::DepthPostpassPipelines,
    pub line_pipeline: pipelines::LazyPipeline,
    pub vertex_line_pipeline: pipelines::LazyPipeline,
    pub probe_ball_pipeline: pipelines::LazyPipeline,
    pub navmesh: NavMeshGizmo,
    pub outline: crate::passes::outline::OutlinePasses,
    pub wireframe: crate::passes::wireframe::WireframePasses,
    pub prepass_pipeline: pipelines::PrepassPipelines,
    pub overdraw: crate::passes::overdraw::OverdrawPasses,
    pub skybox_renderer: skybox::SkyboxRenderer,
}

pub(crate) struct BillboardPasses {
    pub particle_renderer: crate::passes::particles::ParticleRenderer,
    pub ribbon_renderer: crate::passes::ribbons::RibbonRenderer,
    pub stand_ins: crate::passes::stand_ins::StandIns,
    pub scene_depth_layout: wgpu::BindGroupLayout,
}

pub(crate) struct GpuResources {
    pub camera_lighting_layout: wgpu::BindGroupLayout,
    pub entity_bones_layout: wgpu::BindGroupLayout,
    pub textures: Textures,
    pub global: GlobalBindings,
    pub shadows: ShadowSystem,
    pub forward: ForwardPasses,
    pub billboards: BillboardPasses,
    pub ui: crate::ui::UiRenderer,
    pub ssao: ssao::SsaoRenderer,
    pub grade_bake: GradeBake,
    pub post_passes: effects::Passes,
    pub quality: QualityValues,
}

impl GpuResources {
    pub(crate) fn build(
        device: &wgpu::Device,
        gpu: Writes,
        output_format: wgpu::TextureFormat,
    ) -> Self {
        let mut registry = ShaderRegistry::new(rusty_shadergen::engine_shader_dir());
        let camera_lighting_layout = bind_layouts::create_camera_lighting_layout(device);
        let entity_bones_layout = bind_layouts::create_entity_bones_layout(device);
        let textures = create_textures(device, gpu, &mut registry);
        let global = create_global_bindings(device, &camera_lighting_layout, &mut registry);
        let ssao = ssao::SsaoRenderer::new(device, gpu, &mut registry);
        let shader = registry.load(device, "shader.wgsl", "Forward Lit Shader");
        let atlas_shader = registry.load(device, "shadow_atlas.wgsl", "Shadow Atlas Shader");
        let shadow_shaders = [&shader, &atlas_shader];
        let opaque_copy = OpaqueCopyPass::new(device, &mut registry);
        let shadows = create_shadow_system(
            device,
            shadow_shaders,
            (&ssao.no_ao, opaque_copy),
            &textures,
        );
        let forward = create_forward_passes(
            device,
            &shader,
            [
                &camera_lighting_layout,
                &entity_bones_layout,
                &shadows.layout,
            ],
            &textures,
            output_format,
            &mut registry,
        );
        let billboards = create_billboard_passes(
            device,
            gpu,
            &textures,
            [&camera_lighting_layout, &shadows.layout],
            &mut registry,
        );
        let ui = crate::ui::UiRenderer::new(device, gpu, &mut registry);
        Self {
            camera_lighting_layout,
            entity_bones_layout,
            textures,
            global,
            shadows,
            forward,
            billboards,
            ui,
            ssao,
            grade_bake: GradeBake::new(device, &mut registry, effects::all()),
            post_passes: effects::Passes::new(
                device,
                &mut registry,
                &[output_format, OFFSCREEN_FORMAT],
            ),
            quality: QualityValues::default(),
        }
    }
}

fn create_billboard_passes(
    device: &wgpu::Device,
    writes: crate::gpu::ops::Writes,
    textures: &Textures,
    [camera_lighting_layout, shadow_layout]: [&wgpu::BindGroupLayout; 2],
    registry: &mut ShaderRegistry,
) -> BillboardPasses {
    use crate::passes::particles::{ParticleRenderer, SharedLayouts};
    use crate::passes::ribbons::RibbonRenderer;
    use std::rc::Rc;
    let texture_layout = &textures.texture_layout;
    let scene_depth_layout = bind_layouts::create_scene_depth_layout(device);
    let uploader = (device, writes, &textures.mip_generator);
    let sprite = Rc::new(crate::gpu::textures::create_soft_disc_texture(
        uploader,
        texture_layout,
    ));
    let layouts = SharedLayouts {
        texture: texture_layout,
        depth: &scene_depth_layout,
        camera_lighting: camera_lighting_layout,
    };
    BillboardPasses {
        particle_renderer: ParticleRenderer::new(device, layouts, sprite, registry),
        ribbon_renderer: RibbonRenderer::new((device, writes), texture_layout, registry),
        stand_ins: crate::passes::stand_ins::StandIns::new(
            device,
            registry,
            [camera_lighting_layout, shadow_layout],
        ),
        scene_depth_layout,
    }
}

fn create_global_bindings(
    device: &wgpu::Device,
    camera_lighting_layout: &wgpu::BindGroupLayout,
    registry: &mut ShaderRegistry,
) -> GlobalBindings {
    let camera_buffer = CameraBuffer::new(device);

    let lighting_buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Lighting Uniform Buffer"),
        size: std::mem::size_of::<LightingUniform>() as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });

    // One black cube until a frame makes probes resident; no draw selects a slot of
    // it, so the shader never samples it.
    let reflection_probes = ProbeArray::new(device);
    let clusters = ClusterBuffers::new(device);
    let decals = DecalBuffers::new(device);
    let lightmaps = Lightmaps::new(device, false);
    let sky_reflection = SkyReflection::new(device, registry);
    let fog_volume = SharedVolume::new(device);
    let linear_clamp = crate::gpu::linear_clamp(device);
    let global_bind_group = GlobalGroup {
        camera: &camera_buffer.uniform,
        lighting: &lighting_buffer,
        skybox: sky_reflection.view(None),
        cube: &reflection_probes.view,
        clusters: &clusters,
        decals: &decals,
        lightmaps: lightmaps.binding(),
        fog_volume: fog_volume.view(),
        linear_clamp: &linear_clamp,
    }
    .create(device, camera_lighting_layout);

    GlobalBindings {
        camera_buffer,
        lighting_buffer,
        global_bind_group,
        clusters,
        decals,
        lightmaps,
        reflection_probes,
        sky_reflection,
        sky_blend: crate::ibl::sky_cube::Blend::new(device, registry),
        fog_volume,
        linear_clamp,
    }
}

fn create_forward_passes(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    [camera_lighting_layout, entity_bones_layout, shadow_layout]: [&wgpu::BindGroupLayout; 3],
    textures: &Textures,
    output_format: wgpu::TextureFormat,
    registry: &mut ShaderRegistry,
) -> ForwardPasses {
    // Skybox binds a single-texture `GpuTexture.bind_group` at its group(1), so it
    // keeps the single `texture_layout`; the forward pipelines use `material_layout`.
    let untouched = surface::target_state(wgpu::ColorWrites::empty());
    let sky_pass = skybox::SkyPass {
        colour: HDR_FORMAT,
        vertices: POSITIONS,
        targets: [
            velocity_target(wgpu::ColorWrites::ALL),
            untouched.clone(),
            untouched,
        ],
    };
    let skybox_renderer = skybox::SkyboxRenderer::new(
        device,
        [camera_lighting_layout, &textures.texture_layout],
        &sky_pass,
        registry,
    );

    let pl = pipelines::create_pipelines(
        device,
        shader,
        [HDR_FORMAT, output_format],
        camera_lighting_layout,
        entity_bones_layout,
        &textures.material_layout,
        shadow_layout,
    );
    pl.prepass.prime();

    ForwardPasses {
        render_pipeline: pl.forward,
        velocity_pipeline: pl.velocity,
        primed_pipelines: pl.primed,
        ssil_pipelines: pl.ssil,
        transparent_pipelines: pl.transparent,
        depth_postpass_pipelines: pl.depth_postpass,
        line_pipeline: pl.line,
        vertex_line_pipeline: pl.vertex_line,
        probe_ball_pipeline: ball_pipeline(device, registry, &pl.layout, output_format),
        navmesh: NavMeshGizmo::new(device, registry, &pl.layout, output_format),
        outline: OutlinePasses::new(device, registry, &pl.layout, output_format),
        wireframe: crate::passes::wireframe::WireframePasses::new(
            device,
            registry,
            &pl.layout,
            output_format,
        ),
        overdraw: crate::passes::overdraw::OverdrawPasses::new(
            device, shader, &pl.layout, registry,
        ),
        prepass_pipeline: pl.prepass,
        skybox_renderer,
    }
}
