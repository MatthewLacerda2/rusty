use std::path::PathBuf;
use std::sync::Arc;

use glam::Vec3;

use crate::bake::denoise::{self, Oidn};
use crate::bake::progress::{BakeLog, MeshCost, MeshTime, Step};
use crate::bake::report::{self, lightmaps::Measured, Stages};
use rusty_asset::texture_import::decoded;
use rusty_asset::MapRef;
use rusty_lighting::lightmap::{
    AlphaMap, BakeProgress, BakeScene, Clip, MapEncoding, MapReads, UnreadScene,
};
use rusty_scene::lighting::bake_status::BakeAsk;
use rusty_scene::lighting::out_of_date::BakedInputs;
use rusty_scene::lighting::settings::BakeSettings;
use rusty_scene::Scene;

pub mod backend;
mod encoder;
pub mod fits;
pub mod job;
mod leaving;
pub(in crate::bake) mod logged;
mod measure;
mod pages;
mod preview;
pub mod scenes;
mod spill;
mod write;
use backend::Plan;
pub use backend::Ran;
use fits::Held;
pub use job::{BakeOutcome, LightmapBakeJob};
pub use leaving::Leaving;
pub use pages::{encode_pages, EncodedPages};
#[cfg(test)]
use write::content_tag;
pub use write::{apply_encoded, apply_lightmaps};

pub fn lightmap_dir(scene_path: &str) -> PathBuf {
    PathBuf::from(format!(
        "{scene_path}{}",
        rusty_asset::lightmap_page::DIR_SUFFIX
    ))
}

pub fn bake_scene_lightmaps(
    scene: &mut Scene,
    scene_path: Option<&str>,
    settings: &BakeSettings,
) -> Result<usize, String> {
    let ask = BakeAsk::default();
    let baked = bake_scene_lightmaps_logged(scene, scene_path, settings, ask, &mut BakeLog::off());
    baked.map(|b| b.maps)
}

/// A lightmap bake's end.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Baked {
    pub maps: usize,
    pub ran: Ran,
}

pub fn bake_scene_lightmaps_logged(
    scene: &mut Scene,
    scene_path: Option<&str>,
    settings: &BakeSettings,
    ask: BakeAsk,
    log: &mut BakeLog,
) -> Result<Baked, String> {
    rusty_edit::scenes::refuse_several_in_play(scene, "Lighting.BakeLightmaps")?;
    let scene_path = scene_path.ok_or(UNSAVED)?;
    let mut stages = Stages::start();
    spill::sweep(scene_path);
    let input = gather_bake_input(scene);
    let inputs = BakedInputs::of(scene, settings);
    let plan = Plan::of(&input, settings, ask, Held::OneShot)?;
    rusty_render::return_large_frees();
    stages.lap("gather");
    let targets = scenes::Targets::of(scene, scene_path)?;
    let run = logged::bake_logged((&input, settings), &plan, log, &targets)?;
    stages.push("trace", run.trace);
    stages.push("encode", run.encode);
    log.enter(Step::WritingLightmaps);
    let times = &run.measured.times;
    // The GPU traces every mesh at once, so it times none.
    let timed = times.iter().filter(|t| !t.busy.is_zero());
    log.mesh_costs(timed.map(|t| mesh_cost(scene, t)).collect());
    let mut encoded = run.pages;
    let lights = rusty_lighting::lightmap::taken_lights(scene);
    for pages in &mut encoded {
        pages.lights = lights.clone();
        pages.shadowmask = input.shadowmask.clone();
    }
    let written = scenes::apply_scenes(scene, &targets, &encoded, &inputs)?;
    warn_missing_uvs(lightmap_receivers(&input), written);
    stages.lap("write");
    let baked = (&encoded[0], &run.measured);
    keep_report(scene, scene_path, (&input, settings), baked, &stages);
    Ok(Baked {
        maps: written,
        ran: run.measured.ran,
    })
}

fn keep_report(
    scene: &Scene,
    scene_path: &str,
    read: (&BakeScene, &BakeSettings),
    baked: (&EncodedPages, &Measured),
    stages: &Stages,
) {
    let written = report::bytes_under(&lightmap_dir(scene_path));
    let report = report::lightmaps::report(scene, read, baked, stages, written);
    report::keep(scene_path, report);
}

pub(super) fn lend_denoiser(
    progress: BakeProgress,
    settings: &BakeSettings,
    ran: &Ran,
) -> (BakeProgress, Option<Arc<Oidn>>) {
    match denoise::lent(settings, ran.gpu.is_some()) {
        Some(oidn) => (progress.with_denoiser(oidn.clone()), Some(oidn)),
        None => (progress, None),
    }
}

fn mesh_cost(scene: &Scene, time: &MeshTime) -> MeshCost {
    let name = scene.world.name(time.entity).map(|n| n.to_string());
    MeshCost {
        name: name.unwrap_or_else(|| format!("#{}", time.entity)),
        texels: time.texels,
        busy: time.busy,
    }
}

#[cfg(test)]
impl Baked {
    pub(crate) fn on_cpu(maps: usize) -> Self {
        let ran = Ran::cpu("test");
        Self { maps, ran }
    }
}

pub fn lightmap_receivers(input: &BakeScene) -> usize {
    input
        .meshes
        .iter()
        .filter(|m| m.receives_lightmap())
        .count()
}

/// Each mesh with a usable lightmap UV bakes exactly one lightmap, so the difference is the
/// meshes without one.
pub fn missing_uv_report(static_meshes: usize, lightmaps: usize) -> Option<String> {
    let n = static_meshes.saturating_sub(lightmaps);
    let (noun, verb) = if n == 1 {
        ("mesh", "has")
    } else {
        ("meshes", "have")
    };
    (n > 0)
        .then(|| format!("{n} static {noun} {verb} no lightmap UV — enable Generate Lightmap UVs"))
}

fn warn_missing_uvs(static_meshes: usize, lightmaps: usize) {
    if let Some(report) = missing_uv_report(static_meshes, lightmaps) {
        log::warn!("[LightmapBake] {report}");
    }
}

pub const UNSAVED: &str = "save the scene before baking lightmaps";

pub fn gather_bake_input(scene: &Scene) -> BakeScene {
    let unread = crate::bake::paint::painted(scene, UnreadScene::for_lightmaps(scene), None);
    let read = unread.read(MAP_READS, &BakeProgress::default());
    read.expect("nothing cancels it")
}

pub(in crate::bake) const MAP_READS: MapReads<'static> = MapReads {
    average: &texture_average,
    alpha: &texture_alpha,
    kept: &texture_kept,
};

fn texture_alpha(map: &MapRef) -> Option<Arc<AlphaMap>> {
    let file = map.file()?;
    let wrap = rusty_asset::sidecar::texture(&file).wrap_mode;
    let rgba = decoded(&file).ok()?.to_rgba8();
    let alpha = |x, y| rgba.get_pixel(x, y)[3];
    Some(Arc::new(AlphaMap::new(rgba.dimensions(), wrap, alpha)))
}

pub(in crate::bake) fn texture_average(map: &MapRef, encoding: MapEncoding) -> Option<Vec3> {
    average_where(map, encoding, |_, _| true)
}

fn texture_kept(map: &MapRef, encoding: MapEncoding, clip: &Clip) -> Option<Vec3> {
    average_where(map, encoding, |at, size| clip.keeps(at, size))
}

/// Over the texels `keep` takes of an image of a size, `None` where it takes none.
fn average_where(
    map: &MapRef,
    encoding: MapEncoding,
    keep: impl Fn((u32, u32), (u32, u32)) -> bool,
) -> Option<Vec3> {
    let file = map.file()?;
    let image = decoded(&file).ok()?;
    let size = (image.width(), image.height());
    if let Some(floats) = image.as_rgb32f() {
        let kept = floats.enumerate_pixels();
        let kept = kept.filter(|&(x, y, _)| keep((x, y), size));
        return mean(kept.map(|(.., p)| match encoding {
            MapEncoding::Alpha => Vec3::ONE,
            MapEncoding::Colour | MapEncoding::Data => Vec3::from(p.0),
        }));
    }
    let rgba = image.to_rgba8();
    let kept = rgba
        .enumerate_pixels()
        .filter(|&(x, y, _)| keep((x, y), size));
    average_texels(
        kept.map(|(.., p)| match encoding {
            MapEncoding::Alpha => [p[3]; 3],
            MapEncoding::Colour | MapEncoding::Data => [p[0], p[1], p[2]],
        }),
        encoding,
    )
}

fn average_texels(texels: impl Iterator<Item = [u8; 3]>, encoding: MapEncoding) -> Option<Vec3> {
    let read = |b: u8| match encoding {
        MapEncoding::Colour => rusty_core::color::srgb_to_linear(b),
        MapEncoding::Data | MapEncoding::Alpha => f32::from(b) / 255.0,
    };
    mean(texels.map(|rgb| Vec3::from(rgb.map(read))))
}

fn mean(texels: impl Iterator<Item = Vec3>) -> Option<Vec3> {
    let (sum, count) = texels.fold((Vec3::ZERO, 0u32), |(acc, n), texel| (acc + texel, n + 1));
    (count > 0).then(|| sum / count as f32)
}

#[cfg(test)]
mod covered_tests;
#[cfg(test)]
mod fits_tests;
#[cfg(test)]
mod job_tests;
#[cfg(test)]
mod leaving_tests;
#[cfg(test)]
mod limits_tests;
#[cfg(test)]
mod logged_tests;
#[cfg(test)]
pub(crate) mod memory_tests;
#[cfg(test)]
mod pages_memory_tests;
#[cfg(test)]
mod preview_edit_tests;
#[cfg(test)]
mod preview_tests;
#[cfg(test)]
mod report_tests;
#[cfg(test)]
mod shadowmask_tests;
#[cfg(test)]
mod spill_lock_tests;
#[cfg(test)]
mod spill_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod texture_and_page_tests;
#[cfg(test)]
mod write_tests;
