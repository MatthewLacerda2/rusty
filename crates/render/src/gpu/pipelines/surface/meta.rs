use rusty_shadergen::assemble::{assemble, META_FRAGMENT, META_VERTEX};
use rusty_shadergen::params::ParamLayout;
use rusty_shadergen::{compose, engine_shader_dir, PassKind, ShaderRecipe};
use wgpu::naga::Module;

use super::SurfaceShaders;

impl SurfaceShaders {
    /// `shader`'s pipeline for a bake's meta pass, by `build`, and its params; the standard look
    /// where it names none, or one that does not build.
    pub(crate) fn meta_look(
        &self,
        device: &wgpu::Device,
        shader: Option<&str>,
        build: impl Fn(&wgpu::ShaderModule) -> wgpu::RenderPipeline,
    ) -> (wgpu::RenderPipeline, ParamLayout) {
        let named = shader.and_then(|name| match self.authored(device, name, &build) {
            Ok(built) => Some(built),
            Err(e) => {
                log::warn!("[Bake] surface shader {name:?}: {e}; baking the standard shader");
                None
            }
        });
        named.unwrap_or_else(|| {
            let module = standard().unwrap_or_else(|e| panic!("the standard meta pass: {e}"));
            (build(&create(device, module)), ParamLayout::default())
        })
    }

    fn authored(
        &self,
        device: &wgpu::Device,
        name: &str,
        build: impl Fn(&wgpu::ShaderModule) -> wgpu::RenderPipeline,
    ) -> Result<(wgpu::RenderPipeline, ParamLayout), String> {
        let (module, params) = self.builder.compose(name)?;
        let has = |entry: &str| module.entry_points.iter().any(|e| e.name == entry);
        if !has(META_VERTEX) || !has(META_FRAGMENT) {
            return Err(format!(
                "no {META_FRAGMENT}: bake it again with `Shader.Bake`"
            ));
        }
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        // A module may read what a frame binds and this pass does not: only the pipeline says so.
        let pipeline = build(&create(device, module));
        match pollster::block_on(scope.pop()) {
            Some(e) => Err(e.to_string()),
            None => Ok((pipeline, params)),
        }
    }
}

fn create(device: &wgpu::Device, module: Module) -> wgpu::ShaderModule {
    device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("Bake Meta Shader"),
        source: wgpu::ShaderSource::Naga(std::borrow::Cow::Owned(module)),
    })
}

/// The engine's own surface shader with no block over it.
fn standard() -> Result<Module, String> {
    let dir = engine_shader_dir();
    let path = format!("{dir}/shader.wgsl");
    let base = std::fs::read_to_string(&path).map_err(|e| format!("{path}: {e}"))?;
    let recipe = ShaderRecipe {
        pass: PassKind::Surface,
        name: "standard".into(),
        blocks: Vec::new(),
    };
    let source = assemble(&recipe, &base)?;
    compose::compose(&mut compose::composer_with_common(dir)?, &source, &path)
}
