pub(crate) mod budget;
pub(crate) mod build;
pub(crate) mod gpu_rule;
pub(crate) mod headless;
pub(crate) mod limits;
pub(crate) mod resize;
mod shadow_system;
pub(crate) mod textures;
mod warm;

use self::build::GpuResources;
use crate::gpu::pipelines::cache::{self, PipelineKeeper};
use crate::{PixelSize, RenderSwitches, Renderer};
use std::collections::HashMap;
use std::path::PathBuf;

/// The one backend rusty renders on, windowed and headless: Linux on Vulkan. GL would hold
/// the device's floors (`limits`) down for everyone, and its EGL display is process-wide.
pub(crate) const BACKENDS: wgpu::Backends = wgpu::Backends::VULKAN;

pub trait SurfaceWindow:
    wgpu::WindowHandle + wgpu::rwh::HasDisplayHandle + std::fmt::Debug + Clone + 'static
{
}
impl<W> SurfaceWindow for W where
    W: wgpu::WindowHandle + wgpu::rwh::HasDisplayHandle + std::fmt::Debug + Clone + 'static
{
}

impl Renderer {
    pub async fn new(
        window: impl SurfaceWindow,
        size: PixelSize,
        pipelines: Option<PathBuf>,
    ) -> Result<Self, String> {
        // 1. The instance takes the window's display handle, for the surface to present on.
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: BACKENDS,
            ..wgpu::InstanceDescriptor::new_with_display_handle(Box::new(window.clone()))
        });

        // 2. Create Surface & Adapter
        let surface = instance
            .create_surface(window)
            .map_err(|e| format!("failed to create a render surface for the window: {e}"))?;
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
                apply_limit_buckets: false,
            })
            .await
            .map_err(|e| {
                format!(
                    "no Vulkan GPU adapter found: rusty renders on Vulkan only \
                     (install your GPU's Vulkan driver, e.g. Mesa's): {e}"
                )
            })?;

        // 3. Create Device & Queue
        let (device, queue) = adapter
            .request_device(&limits::descriptor(&adapter, limits::WINDOW, None))
            .await
            .map_err(|e| format!("failed to create a GPU device: {e}"))?;

        // 4. Configure surface swapchain.
        let surface_caps = surface.get_capabilities(&adapter);
        let mut config = resize::surface_config(&surface_caps, size);
        let flags = adapter.get_downlevel_capabilities().flags;
        let alias = config.format.remove_srgb_suffix();
        if flags.contains(wgpu::DownlevelFlags::SURFACE_VIEW_FORMATS) && alias != config.format {
            config.view_formats = vec![alias];
        }
        surface.configure(&device, &config);

        let present_modes = surface_caps.present_modes.clone();
        let mut renderer = Self::from_parts(
            (device, queue),
            Some(surface),
            config,
            present_modes,
            None,
            pipelines,
        );
        renderer.warm_pipelines(cfg!(feature = "editor"));
        Ok(renderer)
    }

    pub fn keep_pipelines_in(&mut self, folder: Option<PathBuf>) {
        let folder = cache::wanted_folder(folder);
        self.retained.nursery.keep_by(folder.as_ref());
        let current = self.pipeline_keeper.as_ref().map(|k| k.folder());
        if folder.is_some() && current != folder.as_deref() {
            self.pipeline_keeper = None;
            self.pipeline_keeper = PipelineKeeper::open(&self.device, folder);
        }
    }

    pub(crate) fn from_parts(
        (device, queue): (wgpu::Device, wgpu::Queue),
        surface: Option<wgpu::Surface<'static>>,
        config: wgpu::SurfaceConfiguration,
        present_modes: Vec<wgpu::PresentMode>,
        gpu_permit: Option<budget::Permit>,
        pipelines: Option<PathBuf>,
    ) -> Self {
        let pipelines = cache::wanted_folder(pipelines);
        let pipeline_keeper = PipelineKeeper::open(&device, pipelines.clone());
        crate::gpu::device_errors::watch(&device);
        // Freed streaming decodes must not stay resident.
        crate::stats::return_large_frees();
        let staging = crate::gpu::ops::Staging::new(&device);
        let gpu = GpuResources::build(&device, (&queue, &staging), config.format);
        let mut renderer = Self::assemble(
            device,
            (queue, staging),
            surface,
            config,
            present_modes,
            gpu,
            gpu_permit,
        );
        renderer.pipeline_keeper = pipeline_keeper;
        renderer.retained.nursery.keep_by(pipelines.as_ref());
        // Headless reads lightmap pages and stand-ins in line (a whole first frame); a window
        // on a worker.
        let in_line = renderer.surface.is_none();
        renderer.lightmaps.read_in_line(in_line);
        renderer.stand_ins.read_in_line(in_line);
        renderer.retained.nursery.in_line = in_line;
        renderer.generate_grid_mesh();
        renderer.generate_axis_arrows();
        renderer
    }

    // A flat field-mapping constructor: no logic, just one line per `Renderer`
    // field, so the line/argument counts are inherent to the struct's width.
    #[expect(
        clippy::too_many_arguments,
        clippy::too_many_lines,
        reason = "a flat one-line-per-field constructor: its length is the struct's width (docs/linting.md)"
    )]
    fn assemble(
        device: wgpu::Device,
        (queue, staging): (wgpu::Queue, crate::gpu::ops::Staging),
        surface: Option<wgpu::Surface<'static>>,
        config: wgpu::SurfaceConfiguration,
        present_modes: Vec<wgpu::PresentMode>,
        gpu: GpuResources,
        gpu_permit: Option<budget::Permit>,
    ) -> Self {
        let GpuResources {
            camera_lighting_layout,
            entity_bones_layout,
            textures,
            global,
            shadows,
            forward,
            billboards,
            ui,
            ssao,
            grade_bake,
            post_passes,
            quality,
        } = gpu;
        let draw_buffers =
            crate::gpu::draw_buffers::DrawBuffers::new(&device, &entity_bones_layout);
        let gpu_timer = crate::timing::GpuTimer::new(&device, &queue);
        let solid_layout = |scene| {
            let groups = crate::gpu::groups::Groups {
                global: &camera_lighting_layout,
                scene: Some(scene),
                material: Some(&textures.material_layout),
                draw: &entity_bones_layout,
            };
            crate::gpu::pipelines::forward_layout(&device, groups)
        };
        let casters = &shadows.renderer;
        let surface_shaders = crate::gpu::pipelines::surface::SurfaceShaders::new(
            [
                solid_layout(&shadows.layout),
                casters.clip_layout(&device, &textures.material_layout),
                solid_layout(&billboards.particle_renderer.gpu.dust_layout),
            ],
            crate::postfx::HDR_FORMAT,
        );
        let backend = device.adapter_info().backend;
        let grass = crate::grass::Grass::new(&device);
        let grass_cull = crate::grass::cull::GrassCull::new(&device);
        let hiz = crate::passes::hiz::HiZ::new(&device);
        let windowed = surface.is_some();
        let memory = crate::gpu::memory::MemoryWatch::new(&device, windowed);
        Self {
            device,
            queue,
            surface,
            config,
            present_modes,
            render_pipeline: forward.render_pipeline,
            velocity_pipeline: forward.velocity_pipeline,
            primed_pipelines: forward.primed_pipelines,
            ssil_pipelines: forward.ssil_pipelines,
            post_passes,
            transparent_pipelines: forward.transparent_pipelines,
            depth_postpass_pipelines: forward.depth_postpass_pipelines,
            line_pipeline: forward.line_pipeline,
            vertex_line_pipeline: forward.vertex_line_pipeline,
            wire_cache: Default::default(),
            probe_ball_pipeline: forward.probe_ball_pipeline,
            navmesh: forward.navmesh,
            outline: forward.outline,
            wireframe: forward.wireframe,
            prepass_pipeline: forward.prepass_pipeline,
            overdraw: forward.overdraw,
            ssao,
            grade_bake,
            ray_shade: Default::default(),
            skybox_renderer: forward.skybox_renderer,
            camera_lighting_layout,
            entity_bones_layout,
            texture_layout: textures.texture_layout,
            material_layout: textures.material_layout,
            default_texture: textures.default_texture,
            white_texture: textures.white_texture,
            mip_generator: textures.mip_generator,
            default_material_bind_group: textures.default_material_bind_group,
            camera_buffer: global.camera_buffer,
            lighting_buffer: global.lighting_buffer,
            global_bind_group: global.global_bind_group,
            global_bind_group_dirty: false,
            spare_global_group: Default::default(),
            clusters: global.clusters,
            lightmaps: global.lightmaps,
            fog_volume: global.fog_volume,
            linear_clamp: global.linear_clamp,
            draw_buffers,
            grass,
            grass_cull,
            hiz,
            proxy_volumes: Default::default(),
            unbaked: Default::default(),
            materials: crate::gpu::material_cache::MaterialCache::new(textures.zero_params),
            surface_shaders,
            pipeline_keeper: None,
            instancing: true,
            depth_priming: true,
            priming_recommended: crate::gpu::pipelines::priming::recommended(backend),
            shadow_layout: shadows.layout,
            shadow_renderer: shadows.renderer,
            shadow_uniform_buffer: shadows.uniform_buffer,
            shadow_bind_group: shadows.bind_group,
            opaque_copy: shadows.opaque_copy,
            particle_renderer: billboards.particle_renderer,
            ribbon_renderer: billboards.ribbon_renderer,
            stand_ins: billboards.stand_ins,
            decals: global.decals,
            scene_depth_layout: billboards.scene_depth_layout,
            ui_renderer: ui,
            quality,
            graphics_options: Default::default(),
            render_scale: Default::default(),
            texture_budget: None,
            gpu_meshes: HashMap::new(),
            gpu_textures: Default::default(),
            texture_fallbacks: Default::default(),
            texture_kinds: Default::default(),
            texture_freshness: rusty_core::fs::freshness::Freshness::new(),
            streaming: crate::gpu::textures::streaming::MipStreaming::new(windowed),
            staging,
            grid_vertex_buffer: None,
            grid_count: 0,
            axis_x_buffer: None,
            axis_y_buffer: None,
            axis_z_buffer: None,
            axis_count: 0,
            skybox_texture: None,
            skybox_path: "".to_string(),
            reflection_probes: global.reflection_probes,
            realtime_probes: Default::default(),
            sky_reflection: global.sky_reflection,
            sky_fade: Default::default(),
            sky_blend: global.sky_blend,
            sky_load: None,
            probe_prefilter: Default::default(),
            capture: Default::default(),
            density_view: false,
            switches: RenderSwitches::ON,
            retained: Default::default(),
            draw_poses: Default::default(),
            frame_counters: Default::default(),
            occlusion_cameras: Vec::new(),
            memory,
            uploads: Default::default(),
            gpu_timer,
            render_texture_ids: Default::default(),
            _gpu_permit: gpu_permit,
        }
    }
}
