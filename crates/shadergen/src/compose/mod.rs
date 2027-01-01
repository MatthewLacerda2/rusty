//! The one `naga_oil` composition path: shaders, loaders and the bake all compose here.

pub mod view_modes;

use naga_oil::compose::{
    ComposableModuleDescriptor, Composer, ComposerError, NagaModuleDescriptor, ShaderDefValue,
};
use rusty_core::view_mode::{rows, Row, VIEW_MODES};

pub use naga::Module;

/// In dependency order; [`sources`] splices view modes in.
pub const MODULES: &[&str] = &[
    "depth.wgsl",
    "fullscreen.wgsl",
    "lighting/screen_space.wgsl",
    "numeric.wgsl",
    "hash.wgsl",
    "postfx/ycocg.wgsl",
    "postfx/taa_flicker.wgsl",
    "postfx/taa/io.wgsl",
    "postfx/taa/clamp.wgsl",
    "postfx/taa/line.wgsl",
    "postfx/taa/lock.wgsl",
    "postfx/taa/memory.wgsl",
    "postfx/taa/reactive.wgsl",
    "postfx/taa/surface.wgsl",
    "hiz/hidden.wgsl",
    "hiz/scan.wgsl",
    "reactive.wgsl",
    "particles/forces.wgsl",
    "particles/gpu.wgsl",
    "particles/collide.wgsl",
    "particles/depth_hit.wgsl",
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
    "lighting/ssil_alpha.wgsl",
    "lighting/ssr_march.wgsl",
    "lighting/ssr_vogel.wgsl",
    "lighting/bend.wgsl",
    "lighting/record_texel.wgsl",
    "common.wgsl",
    "postfx/ssr_view.wgsl",
    "lighting/ambient.wgsl",
    "lighting/cascades.wgsl",
    "ibl/ggx.wgsl",
    "sky/motion.wgsl",
    "sky/air.wgsl",
    "sky/box.wgsl",
    "sky/panorama.wgsl",
    "forward/bake_bits.wgsl",
    "forward/grass.wgsl",
    "forward/particle_mesh.wgsl",
    "forward/vertex.wgsl",
    "forward/skin.wgsl",
    "forward/bindings.wgsl",
    "forward/view_inputs.wgsl",
    "forward/maps.wgsl",
    "forward/mapping.wgsl",
    "forward/meta.wgsl",
    "forward/mip_level.wgsl",
    "forward/detail.wgsl",
    "forward/parallax.wgsl",
    "forward/facing.wgsl",
    "forward/specular_aa.wgsl",
    "forward/motion.wgsl",
    "forward/lod_fade.wgsl",
    "forward/cutout.wgsl",
    "forward/surface_vertex.wgsl",
    "forward/shadow_caster.wgsl",
    "forward/clump_light.wgsl",
    "forward/proxy_volume.wgsl",
    "forward/ssr_rays.wgsl",
    "forward/reflection.wgsl",
    "forward/refraction.wgsl",
    "forward/transparent.wgsl",
    "forward/lighting.wgsl",
    "forward/sun_shadow.wgsl",
    "forward/lightmap.wgsl",
    "forward/local_shadow.wgsl",
    "forward/shadowmask.wgsl",
    "forward/layers.wgsl",
    "forward/view_mode.wgsl",
    "forward/dust.wgsl",
    "surface_cache/band.wgsl",
    "postfx/ssil_frame.wgsl",
    "postfx/params.wgsl",
    "postfx/frame.wgsl",
    "postfx/grade.wgsl",
    "rt/tree.wgsl",
    "rt/query.wgsl",
    "rt/trace.wgsl",
    "particles/ray_hit.wgsl",
    "rt/shade.wgsl",
    "rt/bake_cut.wgsl",
    "rt/bake_paint.wgsl",
    "rt/bake.wgsl",
    "rt/bake_rng.wgsl",
    "rt/bake_pane.wgsl",
    "rt/bake_light.wgsl",
    "rt/bake_area.wgsl",
    "rt/bake_emit.wgsl",
    "rt/bake_nee.wgsl",
    "rt/bake_glow.wgsl",
    "surface_cache/cache.wgsl",
    "surface_cache/rings.wgsl",
    "surface_cache/walls.wgsl",
    "surface_cache/tint.wgsl",
    "surface_cache/patch.wgsl",
    "surface_cache/fit.wgsl",
    "surface_cache/inherit.wgsl",
    "surface_cache/seat.wgsl",
    "surface_cache/age.wgsl",
    "surface_cache/held.wgsl",
    "surface_cache/keep.wgsl",
    "surface_cache/look.wgsl",
    "surface_cache/change.wgsl",
    "surface_cache/random.wgsl",
    "surface_cache/lamps.wgsl",
    "surface_cache/glows.wgsl",
    "surface_cache/bounce.wgsl",
    "surface_cache/reflect.wgsl",
    "surface_cache/steady.wgsl",
];

/// Every file a composer reads.
pub fn files() -> Vec<String> {
    let mut files: Vec<String> = MODULES.iter().map(|m| (*m).to_owned()).collect();
    files.extend(view_modes::files(VIEW_MODES));
    files
}

/// What a composer registers, in order: `rows`' modes precede [`view_modes::GATHER`].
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

/// `wireframe/ids.wgsl`, `rt/query.wgsl`, `fs_dust`.
fn new_composer() -> Composer {
    use naga::valid::Capabilities;
    let wanted =
        Capabilities::PRIMITIVE_INDEX | Capabilities::RAY_QUERY | Capabilities::EARLY_DEPTH_TEST;
    Composer::default().with_capabilities(Capabilities::default() | wanted)
}

/// With this thread's view modes.
pub fn composer_with_common(base: &str) -> Result<Composer, String> {
    let mut composer = new_composer();
    for (module, source) in sources(base, &rows())? {
        add_engine(&mut composer, &module, &source)?;
    }
    Ok(composer)
}

fn add_engine(composer: &mut Composer, module: &str, source: &str) -> Result<(), String> {
    composer
        .add_composable_module(ComposableModuleDescriptor {
            source,
            file_path: module,
            // `common.wgsl` has no `#define_import_path`: without this name
            // `add_composable_module` fails with `NoModuleName`.
            as_name: (module == "common.wgsl").then(|| "common".to_owned()),
            ..Default::default()
        })
        .map(|_| ())
        .map_err(|e| format!("{module} failed to compose: {e:?}"))
}

/// What [`composer_lenient`] registers from `base`: [`MODULES`] plus the tree's view modes.
pub fn listed(base: &str) -> Vec<String> {
    let mut modes: Vec<String> = std::fs::read_dir(format!("{base}/{}", view_modes::DIR))
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .filter(|name| name.ends_with(".wgsl"))
        .map(|name| format!("{}/{name}", view_modes::DIR))
        .collect();
    modes.sort();
    if !modes.is_empty() {
        modes.push(view_modes::DISPATCH.to_owned());
    }
    let mut out = Vec::new();
    for module in MODULES {
        if *module == view_modes::GATHER {
            out.append(&mut modes);
        }
        out.push((*module).to_owned());
    }
    out
}

/// [`composer_with_common`] for an older tree: failing modules come back with their reason.
pub fn composer_lenient(base: &str) -> (Composer, Vec<(String, String)>) {
    let mut composer = new_composer();
    let mut broken = Vec::new();
    for module in listed(base) {
        if let Err(why) = add_listed(&mut composer, base, &module) {
            broken.push((module, why));
        }
    }
    (composer, broken)
}

/// One module of [`listed`]; the dispatch covers the rows whose file `base` holds.
pub fn add_listed(composer: &mut Composer, base: &str, module: &str) -> Result<(), String> {
    let source = if module == view_modes::DISPATCH {
        let held: Vec<Row> = rows()
            .into_iter()
            .filter(|row| {
                std::path::Path::new(&format!("{base}/{}", view_modes::file(row))).is_file()
            })
            .collect();
        view_modes::dispatch(&held)
    } else {
        read(base, module)?
    };
    add_engine(composer, module, &source)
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
    compose_with(composer, source, file_path, &[])
}

/// Under it `rt::trace` asks the GPU's ray queries.
pub const HARDWARE_RAYS: &str = "HARDWARE_RAYS";
pub const CACHE_LIT: &str = "CACHE_LIT";

pub fn compose_with(
    composer: &mut Composer,
    source: &str,
    file_path: &str,
    defines: &[&str],
) -> Result<Module, String> {
    try_compose(composer, source, file_path, defines).map_err(|e| format!("{e:?}"))
}

pub(crate) fn try_compose(
    composer: &mut Composer,
    source: &str,
    file_path: &str,
    defines: &[&str],
) -> Result<Module, Box<ComposerError>> {
    let on = |name: &&str| ((*name).to_owned(), ShaderDefValue::Bool(true));
    composer
        .make_naga_module(NagaModuleDescriptor {
            source,
            file_path,
            shader_defs: defines.iter().map(on).collect(),
            ..Default::default()
        })
        .map_err(Box::new)
}
