use std::path::{Path, PathBuf};

use rusty_shadergen::assemble::{CUT_PREPASS, CUT_SHADOW};
use rusty_shadergen::params::{resolve_module, ParamLayout};
use rusty_shadergen::{baked, baked::Baked, compose, engine_shader_dir, DEFAULT_OUT_DIR};
use wgpu::naga::{Module, ShaderStage};

use super::SurfacePipelines;
use crate::gpu::pipelines::surface_pipelines;

/// Last, `Baked::animated` and `Baked::casts_still`.
pub(super) type Built = (SurfacePipelines, ParamLayout, [bool; 2]);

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

    fn path_of(&self, name: &str) -> Result<PathBuf, String> {
        let dirs: Vec<&str> = self.dirs.iter().map(String::as_str).collect();
        resolve_module(&dirs, name)
            .ok_or_else(|| format!("no `{name}.wgsl` in {}", self.dirs.join(" or ")))
    }

    #[cfg(any(test, feature = "dev"))]
    pub(super) fn compose(&self, name: &str) -> Result<(Module, ParamLayout), String> {
        let path = self.path_of(name)?;
        let (module, baked) = composed(&path)?;
        Ok((module, baked.layout(&path)?))
    }

    pub(super) fn build(&self, device: &wgpu::Device, name: &str) -> Result<Built, String> {
        let path = &self.path_of(name)?;
        let (module, baked) = composed(path)?;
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
            ("fs_main_ssil", fragment),
            ("fs_velocity_ssil", fragment),
            ("fs_velocity_ssr_ssil", fragment),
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
            None => {
                let clock = [baked.animated(), baked.casts_still()];
                Ok((pipelines, baked.layout(path)?, clock))
            }
        }
    }
}

fn composed(path: &Path) -> Result<(Module, Baked), String> {
    let baked = baked::load(path)?;
    let mut composer = compose::composer_with_common(engine_shader_dir())?;
    let module = compose::compose(&mut composer, &baked.source, &path.to_string_lossy())?;
    Ok((module, baked))
}
