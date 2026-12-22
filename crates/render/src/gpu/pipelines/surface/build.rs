use std::path::Path;

use rusty_shadergen::assemble::{CUT_PREPASS, CUT_SHADOW};
use rusty_shadergen::params::{resolve_module, ParamLayout};
use rusty_shadergen::{baked, compose, engine_shader_dir, DEFAULT_OUT_DIR};
use wgpu::naga::ShaderStage;

use super::SurfacePipelines;
use crate::gpu::pipelines::surface_pipelines;

pub(super) type Built = (SurfacePipelines, ParamLayout);

/// What a compile needs of [`super::SurfaceShaders`], on any thread.
#[derive(Clone)]
pub(super) struct Builder {
    layout: wgpu::PipelineLayout,
    shadow_layout: wgpu::PipelineLayout,
    format: wgpu::TextureFormat,
    pub dirs: Vec<String>,
}

impl Builder {
    pub(super) fn new(
        [layout, shadow_layout]: [wgpu::PipelineLayout; 2],
        format: wgpu::TextureFormat,
    ) -> Self {
        Self {
            layout,
            shadow_layout,
            format,
            dirs: vec![DEFAULT_OUT_DIR.into(), engine_shader_dir().into()],
        }
    }

    pub(super) fn build(&self, device: &wgpu::Device, name: &str) -> Result<Built, String> {
        let dirs: Vec<&str> = self.dirs.iter().map(String::as_str).collect();
        match resolve_module(&dirs, name) {
            Some(path) => self.build_module(device, &path),
            None => Err(format!("no `{name}.wgsl` in {}", self.dirs.join(" or "))),
        }
    }

    fn build_module(&self, device: &wgpu::Device, path: &Path) -> Result<Built, String> {
        let baked = baked::load(path)?;
        let mut composer = compose::composer_with_common(engine_shader_dir())?;
        let module = compose::compose(&mut composer, &baked.source, &path.to_string_lossy())?;
        let has = |entry: &str, stage| {
            module
                .entry_points
                .iter()
                .any(|e| e.name == entry && e.stage == stage)
        };
        let (vertex, fragment) = (ShaderStage::Vertex, ShaderStage::Fragment);
        let colour = [("vs_main", vertex), ("fs_main", fragment)];
        let motion = [
            ("vs_velocity", vertex),
            ("fs_velocity", fragment),
            ("fs_velocity_ssr", fragment),
            ("fs_depth_postpass", fragment),
            ("fs_transparent", fragment),
            ("fs_ssr_transparent", fragment),
        ];
        for (entry, stage) in colour.into_iter().chain(motion) {
            if !has(entry, stage) {
                return Err(format!("not a surface shader (no {entry})"));
            }
        }
        let cuts = has(CUT_PREPASS, fragment) && has(CUT_SHADOW, fragment);
        let counted = has("fs_overdraw", fragment);
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Surface Variant Shader"),
            source: wgpu::ShaderSource::Naga(std::borrow::Cow::Owned(module)),
        });
        let layouts = [&self.layout, &self.shadow_layout];
        let pipelines = surface_pipelines(device, &shader, self.format, layouts, cuts, counted);
        match pollster::block_on(scope.pop()) {
            Some(e) => Err(e.to_string()),
            None => Ok((pipelines, baked.layout(path)?)),
        }
    }
}
