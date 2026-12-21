//! The one `naga_oil` composition path: engine shaders, authored-shader loaders and the
//! bake all compose here, so a bake validates with exactly the code that loads it.

use naga_oil::compose::{ComposableModuleDescriptor, Composer, NagaModuleDescriptor};

pub use naga::Module;

/// In dependency order: a module is registered after the modules it imports.
pub const MODULES: &[&str] = &[
    "depth.wgsl",
    "fullscreen.wgsl",
    "lighting/screen_space.wgsl",
    "numeric.wgsl",
    "postfx/ycocg.wgsl",
    "postfx/taa_flicker.wgsl",
    "postfx/taa/io.wgsl",
    "postfx/taa/surface.wgsl",
    "hiz/hidden.wgsl",
    "reactive.wgsl",
    "particles/gpu.wgsl",
    "lighting/sh.wgsl",
    "color/srgb.wgsl",
    "sky/noise.wgsl",
    "sky/look.wgsl",
    "fog/height.wgsl",
    "fog/volumetric.wgsl",
    "lighting/falloff.wgsl",
    "lighting/reflection_probe.wgsl",
    "lighting/environment.wgsl",
    "lighting/ssr_surface.wgsl",
    "lighting/ssr_march.wgsl",
    "lighting/ssr_vogel.wgsl",
    "common.wgsl",
    "postfx/ssr_view.wgsl",
    "lighting/ambient.wgsl",
    "lighting/cascades.wgsl",
    "ibl/ggx.wgsl",
    "sky/motion.wgsl",
    "sky/air.wgsl",
    "forward/bindings.wgsl",
    "forward/view_mode.wgsl",
    "forward/maps.wgsl",
    "forward/mapping.wgsl",
    "forward/mip_level.wgsl",
    "forward/detail.wgsl",
    "forward/parallax.wgsl",
    "forward/facing.wgsl",
    "forward/specular_aa.wgsl",
    "forward/motion.wgsl",
    "forward/shadow_caster.wgsl",
    "forward/proxy_volume.wgsl",
    "forward/ssr_rays.wgsl",
    "forward/transparent.wgsl",
    "forward/lighting.wgsl",
    "forward/lightmap.wgsl",
    "forward/reflection.wgsl",
    "forward/local_shadow.wgsl",
    "forward/shadowmask.wgsl",
    "forward/layers.wgsl",
    "postfx/params.wgsl",
    "postfx/frame.wgsl",
    "postfx/grade.wgsl",
    "rt/trace.wgsl",
    "rt/bake.wgsl",
    "rt/bake_rng.wgsl",
    "rt/bake_light.wgsl",
    "rt/bake_area.wgsl",
    "rt/bake_emit.wgsl",
    "rt/bake_nee.wgsl",
    "postfx/ssr_shade.wgsl",
];

pub fn composer_with_common(base: &str) -> Result<Composer, String> {
    let (composer, broken) = composer_lenient(base);
    match broken.into_iter().next() {
        Some((_, why)) => Err(why),
        None => Ok(composer),
    }
}

/// [`composer_with_common`] for a tree that may not hold every module of [`MODULES`]
/// (an older commit's): a module that is missing or does not compose is left out and
/// returned with its reason, and the rest are registered.
pub fn composer_lenient(base: &str) -> (Composer, Vec<(String, String)>) {
    let mut composer = Composer::default();
    let mut broken = Vec::new();
    for module in MODULES {
        if let Err(why) = add_listed(&mut composer, base, module) {
            broken.push(((*module).to_string(), why));
        }
    }
    (composer, broken)
}

/// One module of [`MODULES`] into `composer`; a caller retries it once its imports register.
pub fn add_listed(composer: &mut Composer, base: &str, module: &str) -> Result<(), String> {
    let path = format!("{base}/{module}");
    let source = std::fs::read_to_string(&path).map_err(|e| format!("cannot read {path}: {e}"))?;
    composer
        .add_composable_module(ComposableModuleDescriptor {
            source: &source,
            file_path: module,
            // `common.wgsl` has no `#define_import_path`: without this name
            // `add_composable_module` fails with `NoModuleName`.
            as_name: (module == "common.wgsl").then(|| "common".to_owned()),
            ..Default::default()
        })
        .map(|_| ())
        .map_err(|e| format!("{module} failed to compose: {e:?}"))
}

pub fn add_module(composer: &mut Composer, base: &str, module: &str) -> Result<(), String> {
    let path = format!("{base}/{module}");
    let source = std::fs::read_to_string(&path).map_err(|e| format!("cannot read {path}: {e}"))?;
    add_source(composer, module, &source)
}

pub fn add_source(composer: &mut Composer, module: &str, source: &str) -> Result<(), String> {
    composer
        .add_composable_module(ComposableModuleDescriptor {
            source,
            file_path: module,
            ..Default::default()
        })
        .map(|_| ())
        .map_err(|e| format!("{module} failed to compose: {e:?}"))
}

pub fn compose(composer: &mut Composer, source: &str, file_path: &str) -> Result<Module, String> {
    composer
        .make_naga_module(NagaModuleDescriptor {
            source,
            file_path,
            ..Default::default()
        })
        .map_err(|e| format!("{e:?}"))
}
