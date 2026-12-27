pub mod cost;

use naga_oil::compose::Composer;

use rusty_shadergen::compose;

pub struct ShaderRegistry {
    composer: Composer,
    base: String,
    added: Vec<String>,
}

impl ShaderRegistry {
    pub fn new(base: impl Into<String>) -> Self {
        Self::try_new(base).unwrap_or_else(|e| panic!("ShaderRegistry: {e}"))
    }

    pub(crate) fn try_new(base: impl Into<String>) -> Result<Self, String> {
        let base = base.into();
        let composer = compose::composer_with_common(&base)?;
        Ok(Self {
            composer,
            base,
            added: Vec::new(),
        })
    }

    pub(crate) fn try_add_module(&mut self, module: &str) -> Result<(), String> {
        compose::add_module(&mut self.composer, &self.base, module)?;
        self.added.push(module.to_string());
        Ok(())
    }

    pub(crate) fn has_module(&self, module: &str) -> bool {
        self.added.iter().any(|m| m == module)
    }

    pub fn add_module(&mut self, module: &str) {
        if self.added.iter().any(|m| m == module) {
            return;
        }
        compose::add_module(&mut self.composer, &self.base, module)
            .unwrap_or_else(|e| panic!("ShaderRegistry: {e}"));
        self.added.push(module.to_string());
    }

    /// Compose `source` (labelled `name` in errors) into a validated naga module.
    ///
    /// # Panics
    /// On a shader error.
    pub fn compose_source(&mut self, source: &str, name: &str) -> compose::Module {
        compose::compose(&mut self.composer, source, name)
            .unwrap_or_else(|e| panic!("ShaderRegistry: {name} failed to compose: {e}"))
    }

    pub fn load_source(
        &mut self,
        device: &wgpu::Device,
        source: &str,
        name: &str,
    ) -> wgpu::ShaderModule {
        let naga_module = self.compose_source(source, name);
        device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(name),
            source: wgpu::ShaderSource::Naga(std::borrow::Cow::Owned(naga_module)),
        })
    }

    pub(crate) fn compose(&mut self, name: &str) -> compose::Module {
        self.compose_with(name, &[])
    }

    pub(crate) fn compose_with(&mut self, name: &str, defines: &[&str]) -> compose::Module {
        let path = format!("{}/{name}", self.base);
        let source = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("ShaderRegistry: cannot read {path}: {e}"));
        compose::compose_with(&mut self.composer, &source, &path, defines)
            .unwrap_or_else(|e| panic!("ShaderRegistry: {path} failed to compose: {e}"))
    }

    pub fn load(&mut self, device: &wgpu::Device, name: &str, label: &str) -> wgpu::ShaderModule {
        self.load_with(device, (name, label), &[])
    }

    pub(crate) fn load_with(
        &mut self,
        device: &wgpu::Device,
        (name, label): (&str, &str),
        defines: &[&str],
    ) -> wgpu::ShaderModule {
        let naga_module = self.compose_with(name, defines);
        device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(label),
            source: wgpu::ShaderSource::Naga(std::borrow::Cow::Owned(naga_module)),
        })
    }
}

/// Every `.wgsl` under `dir`, as paths relative to it, sorted.
pub(crate) fn walk(dir: &std::path::Path) -> Vec<String> {
    fn go(root: &std::path::Path, at: &std::path::Path, out: &mut Vec<String>) {
        for entry in std::fs::read_dir(at).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                go(root, &path, out);
            } else if path.extension().is_some_and(|e| e == "wgsl") {
                let rel = path.strip_prefix(root).unwrap();
                out.push(rel.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    let mut out = Vec::new();
    go(dir, dir, &mut out);
    out.sort();
    out
}

/// Files that cannot compose on their own, each with its reason.
pub(crate) fn skipped(_name: &str) -> Option<&'static str> {
    None
}

/// [`try_register_walk`] past every module the renderer's composer registers
/// ([`compose::files`]), panicking on a module that does not register.
#[cfg(test)]
pub(crate) fn register_walk(registry: &mut ShaderRegistry, base: &str) -> Vec<String> {
    let (tops, broken) = try_register_walk(registry, base, &compose::files());
    if let Some((name, why)) = broken.first() {
        panic!("ShaderRegistry: {name}: {why}");
    }
    tops
}

/// Registers the modules `registered` lacks; returns the top-level shaders and each module that
/// failed (unreadable too). Modules retry until a pass adds none.
pub(crate) fn try_register_walk(
    registry: &mut ShaderRegistry,
    base: &str,
    registered: &[String],
) -> (Vec<String>, Vec<(String, String)>) {
    let (mut pending, mut tops, mut unread) = (Vec::new(), Vec::new(), Vec::new());
    for name in walk(std::path::Path::new(base)) {
        if registered.contains(&name) {
            continue;
        }
        let path = format!("{base}/{name}");
        let source = match std::fs::read_to_string(&path) {
            Ok(source) => source,
            Err(e) => {
                unread.push((name, format!("cannot read {path}: {e}")));
                continue;
            }
        };
        if source.contains("#define_import_path") {
            pending.push(name);
        } else if skipped(&name).is_none() {
            tops.push(name);
        }
    }
    loop {
        let before = pending.len();
        let mut failed = Vec::new();
        for name in pending {
            if let Err(why) = registry.try_add_module(&name) {
                failed.push((name, why));
            }
        }
        if failed.is_empty() || failed.len() == before {
            unread.extend(failed);
            return (tops, unread);
        }
        pending = failed.into_iter().map(|(name, _)| name).collect();
    }
}

#[cfg(test)]
mod tests {
    use super::{register_walk, walk, ShaderRegistry};
    use rusty_shadergen::compose;
    use rusty_shadergen::validate::validate;

    /// Every shader of `engine/shaders/` composes without a GPU.
    #[test]
    fn all_shaders_compose() {
        let base = rusty_shadergen::engine_shader_dir();
        let mut registry = ShaderRegistry::new(base);
        for name in register_walk(&mut registry, base) {
            let module = registry.compose(&name);
            assert!(
                !module.entry_points.is_empty(),
                "{name} composed but has no entry points"
            );
        }
    }

    #[test]
    fn the_tracing_shaders_compose_with_hardware_rays() {
        let mut registry = ShaderRegistry::new(rusty_shadergen::engine_shader_dir());
        for name in [
            "rt/probe.wgsl",
            "postfx/ssr_rays.wgsl",
            "postfx/ssr_transparent.wgsl",
            "surface_cache/rays.wgsl",
        ] {
            let queries = |m: &compose::Module| {
                let ray = |t: &naga::Type| matches!(t.inner, naga::TypeInner::RayQuery { .. });
                m.types.iter().any(|(_, t)| ray(t))
            };
            let hardware = registry.compose_with(name, &[compose::HARDWARE_RAYS]);
            assert!(queries(&hardware), "{name} asks ray queries");
            assert!(!queries(&registry.compose(name)), "{name} walks without");
        }
    }

    #[test]
    fn a_reflections_rays_bind_the_surface_cache_only_when_it_lights_them() {
        let mut registry = ShaderRegistry::new(rusty_shadergen::engine_shader_dir());
        for name in ["postfx/ssr_rays.wgsl", "postfx/ssr_transparent.wgsl"] {
            let mut bound = |defines: &[&str]| {
                let module = registry.compose_with(name, defines);
                let globals = module.global_variables.iter();
                let own = globals.filter_map(|(_, v)| v.binding.as_ref());
                own.filter(|b| b.group == 1 && b.binding >= 2).count()
            };
            assert_eq!(bound(&[]), 0, "{name}");
            let cached = [compose::CACHE_LIT, compose::HARDWARE_RAYS];
            assert_eq!(bound(&cached[..1]), 5, "{name}, walked");
            assert_eq!(bound(&cached), 5, "{name}, asked");
        }
    }

    #[test]
    fn a_broken_top_level_shader_fails_the_walk_naming_it() {
        let dir = rusty_test_support::temp::dir().join("rusty-2726");
        let base = rusty_shadergen::engine_shader_dir();
        for name in walk(std::path::Path::new(&base)) {
            let to = dir.join(&name);
            std::fs::create_dir_all(to.parent().unwrap()).unwrap();
            std::fs::copy(format!("{base}/{name}"), to).unwrap();
        }
        std::fs::write(dir.join("broken_2726.wgsl"), "fn nope( {").unwrap();
        let copy = dir.to_string_lossy().into_owned();
        let err = std::panic::catch_unwind(|| {
            let mut registry = ShaderRegistry::new(copy.clone());
            for name in register_walk(&mut registry, &copy) {
                registry.compose(&name);
            }
        })
        .expect_err("a broken shader passed the walk");
        let msg = err.downcast_ref::<String>().cloned().unwrap_or_default();
        assert!(msg.contains("broken_2726.wgsl"), "unnamed: {msg}");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn bake_validation_and_load_compose_identically() {
        let base = rusty_shadergen::engine_shader_dir();
        let mut registry = ShaderRegistry::new(base);
        for name in register_walk(&mut registry, base) {
            let source =
                std::fs::read_to_string(format!("{}/{name}", rusty_shadergen::engine_shader_dir()))
                    .unwrap();
            let baked =
                validate(rusty_shadergen::engine_shader_dir(), &source).expect("bake validates");
            let loaded: Vec<String> = registry
                .compose(&name)
                .entry_points
                .iter()
                .map(|e| e.name.clone())
                .collect();
            assert_eq!(baked, loaded, "{name}: bake and load disagree");
        }

        let dir = rusty_test_support::temp::dir().join("rusty-722");
        std::fs::create_dir_all(&dir).unwrap();
        for module in compose::files() {
            let to = dir.join(&module);
            std::fs::create_dir_all(to.parent().unwrap()).unwrap();
            std::fs::copy(
                format!("{}/{module}", rusty_shadergen::engine_shader_dir()),
                to,
            )
            .unwrap();
        }
        // Names a `common` struct that does not exist: naga rejects the unknown type.
        let bad = "#import common::{CameraUniforms}\n\
            @group(0) @binding(0) var<uniform> camera: NoSuchStruct;\n\
            @fragment fn fs_main() -> @location(0) vec4<f32> { return vec4<f32>(0.0); }";
        std::fs::write(dir.join("bad.wgsl"), bad).unwrap();
        let base = dir.to_string_lossy().into_owned();
        assert!(
            validate(&base, bad).is_err(),
            "bake accepted a broken module"
        );
        let load =
            std::panic::catch_unwind(|| ShaderRegistry::new(base.clone()).compose("bad.wgsl"));
        assert!(load.is_err(), "load accepted a module the bake rejects");
        std::fs::remove_dir_all(&dir).ok();
    }
}
