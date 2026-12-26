use super::{super::layout, Path};
use crate::gpu::fullscreen::Fullscreen;
use crate::gpu::pipelines::cache::CachedDevice as _;
use crate::gpu::pipelines::LazyPipeline;
use crate::gpu::shaders::ShaderRegistry;
use crate::postfx::HDR_FORMAT;

/// `file` as the device's best path composes it.
pub(crate) fn load(
    device: &wgpu::Device,
    registry: &mut ShaderRegistry,
    file: &str,
) -> wgpu::ShaderModule {
    registry.load_with(device, (file, file), Path::best(device).defines())
}

/// A shader's `fs_ray` over `rt::trace`, for each path ([`RayCompute`]: its `cs_ray`). Only the
/// device's best is warmed: the walk composes on its first use, after a failure or a
/// developer's switch.
pub(crate) struct RayPipeline<P = wgpu::RenderPipeline> {
    best: (Path, LazyPipeline<P>),
    walk: LazyPipeline<P>,
}

pub(crate) type RayCompute = RayPipeline<wgpu::ComputePipeline>;

type Shader<'a> = (&'static str, &'a wgpu::ShaderModule);
type Make<P> = fn(&wgpu::Device, Shader, &wgpu::PipelineLayout) -> P;

impl RayPipeline {
    /// `module` is `file` as [`load`] made it; `groups` come before the tree's.
    pub(crate) fn new(
        device: &wgpu::Device,
        shader: Shader,
        groups: [&wgpu::BindGroupLayout; 3],
    ) -> Self {
        Self::made(device, shader, groups, fragment)
    }
}

impl RayCompute {
    /// As [`RayPipeline::new`].
    pub(crate) fn compute(
        device: &wgpu::Device,
        shader: Shader,
        groups: [&wgpu::BindGroupLayout; 3],
    ) -> Self {
        Self::made(device, shader, groups, compute)
    }
}

impl<P: 'static> RayPipeline<P> {
    fn made(
        device: &wgpu::Device,
        (file, module): Shader,
        groups: [&wgpu::BindGroupLayout; 3],
        make: Make<P>,
    ) -> Self {
        let best = Path::best(device);
        let at = |path, module: Option<wgpu::ShaderModule>| {
            let groups = groups.map(Clone::clone);
            LazyPipeline::new(device, move |device| {
                let walk = || {
                    let mut registry = ShaderRegistry::new(rusty_shadergen::engine_shader_dir());
                    registry.load(device, file, file)
                };
                let module = module.clone().unwrap_or_else(walk);
                let layout = pipeline_layout(device, file, &groups, path);
                make(device, (file, &module), &layout)
            })
        };
        Self {
            best: (best, at(best, Some(module.clone()))),
            walk: at(Path::Shader, None),
        }
    }

    pub(crate) fn get(&self, path: Path) -> &P {
        match path == self.best.0 {
            true => self.best.1.get(),
            false => self.walk.get(),
        }
    }

    pub(crate) fn warmed(&self) -> &LazyPipeline<P> {
        &self.best.1
    }
}

fn pipeline_layout(
    device: &wgpu::Device,
    label: &str,
    [a, b, c]: &[wgpu::BindGroupLayout; 3],
    path: Path,
) -> wgpu::PipelineLayout {
    let tree = layout(device, path);
    device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(label),
        bind_group_layouts: &[Some(a), Some(b), Some(c), Some(&tree)],
        immediate_size: 0,
    })
}

fn fragment(
    device: &wgpu::Device,
    (label, shader): Shader,
    layout: &wgpu::PipelineLayout,
) -> wgpu::RenderPipeline {
    Fullscreen {
        label,
        shader,
        layout,
        vs: "vs_fullscreen",
        fs: "fs_ray",
    }
    .colour(device, &[Some(HDR_FORMAT.into())])
}

fn compute(
    device: &wgpu::Device,
    (label, module): Shader,
    layout: &wgpu::PipelineLayout,
) -> wgpu::ComputePipeline {
    device.cached_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        module,
        entry_point: Some("cs_ray"),
        compilation_options: Default::default(),
        cache: None,
    })
}
