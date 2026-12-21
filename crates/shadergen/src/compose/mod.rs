//! The one `naga_oil` composition path: engine shaders, authored-shader loaders and the
//! bake all compose here, so a bake validates with exactly the code that loads it.

pub mod view_modes;

use naga_oil::compose::{ComposableModuleDescriptor, Composer, NagaModuleDescriptor};
use rusty_core::view_mode::{rows, Row, VIEW_MODES};

pub use naga::Module;

/// In dependency order: a module is registered after the modules it imports; [`sources`]
/// splices the view modes in.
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
    "forward/view_inputs.wgsl",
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
    "forward/view_mode.wgsl",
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

/// Every engine module file a composer reads.
pub fn files() -> Vec<String> {
    let mut files: Vec<String> = MODULES.iter().map(|m| (*m).to_owned()).collect();
    files.extend(view_modes::files(VIEW_MODES));
    files
}

/// What a composer registers, in order: `rows`' modes and dispatch go before
/// [`view_modes::GATHER`].
pub fn sources(base: &str, rows: &[Row]) -> Result<Vec<(String, String)>, String> {
    let mut out = Vec::new();
    for module in MODULES {
        if *module == view_modes::GATHER {
            out.extend(view_modes::sources(base, rows)?);
        }
        out.push(((*module).to_owned(), read(base, module)?));
    }
    Ok(out)
}

fn read(base: &str, module: &str) -> Result<String, String> {
    let path = format!("{base}/{module}");
    std::fs::read_to_string(&path).map_err(|e| format!("cannot read {path}: {e}"))
}

/// Every engine module, with this thread's view modes.
pub fn composer_with_common(base: &str) -> Result<Composer, String> {
    let mut composer = Composer::default();
    for (module, source) in sources(base, &rows())? {
        composer
            .add_composable_module(ComposableModuleDescriptor {
                source: &source,
                file_path: &module,
                // `common.wgsl` has no `#define_import_path`: without this name
                // `add_composable_module` fails with `NoModuleName`.
                as_name: (module == "common.wgsl").then(|| "common".to_owned()),
                ..Default::default()
            })
            .map_err(|e| format!("{module} failed to compose: {e:?}"))?;
    }
    Ok(composer)
}

pub fn add_module(composer: &mut Composer, base: &str, module: &str) -> Result<(), String> {
    let source = read(base, module)?;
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
