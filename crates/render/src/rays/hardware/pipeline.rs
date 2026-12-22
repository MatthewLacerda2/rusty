use super::{super::layout, Path};
use crate::gpu::fullscreen::Fullscreen;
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

/// A shader's `fs_ray` over `rt::trace`, for each path. Only the device's best is warmed:
/// the walk composes on its first draw, after a failure or a developer's switch.
pub(crate) struct RayPipeline {
    best: (Path, LazyPipeline),
    walk: LazyPipeline,
}

impl RayPipeline {
    /// `module` is `file` as [`load`] made it; `groups` come before the tree's.
    pub(crate) fn new(
        device: &wgpu::Device,
        (file, module): (&'static str, &wgpu::ShaderModule),
        groups: [&wgpu::BindGroupLayout; 3],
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
                pipeline(device, (file, &module), &groups, path)
            })
        };
        Self {
            best: (best, at(best, Some(module.clone()))),
            walk: at(Path::Shader, None),
        }
    }

    pub(crate) fn get(&self, path: Path) -> &wgpu::RenderPipeline {
        match path == self.best.0 {
            true => self.best.1.get(),
            false => self.walk.get(),
        }
    }

    pub(crate) fn warmed(&self) -> &LazyPipeline {
        &self.best.1
    }
}

fn pipeline(
    device: &wgpu::Device,
    (label, shader): (&str, &wgpu::ShaderModule),
    [a, b, c]: &[wgpu::BindGroupLayout; 3],
    path: Path,
) -> wgpu::RenderPipeline {
    let tree = layout(device, path);
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(label),
        bind_group_layouts: &[Some(a), Some(b), Some(c), Some(&tree)],
        immediate_size: 0,
    });
    Fullscreen {
        label,
        shader,
        layout: &layout,
        vs: "vs_fullscreen",
        fs: "fs_ray",
    }
    .colour(device, &[Some(HDR_FORMAT.into())])
}
