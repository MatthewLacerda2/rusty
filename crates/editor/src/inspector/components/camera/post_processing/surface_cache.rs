//! The Surface Cache Global Illumination section: its switch and, while on, its
//! intensity, its quality level and, at `Custom`, its patches, rays and resolution, under SSIL's.

use super::{count_row, knob, knob_row, quality_row, slider_row, toggle, Section};
use rusty_components::SurfaceCache;
use rusty_core::settings::quality::{EffectQuality, SurfaceCacheQuality as Quality};
use rusty_edit::authoring::rendering::post_processing::surface_cache;
use rusty_scene::PostProcessingComponent;

pub(super) const SECTION: Section = Section {
    effect: "surface_cache",
    group: None,
    order: 54,
    draw,
};

fn draw(ui: &mut egui::Ui, world: &mut rusty_ecs::World, id: u32, vc: &PostProcessingComponent) {
    ui.add_space(3.0);
    ui.label("Surface Cache Global Illumination");
    let on = vc.surface_cache.active;
    let label = "  Surface Cache Active";
    toggle(ui, (&mut *world, id), label, on, surface_cache::set_active);
    if !on {
        return;
    }
    let knob = knob(surface_cache::EFFECT.knobs, "intensity");
    let range = 0.0..=SurfaceCache::MAX_INTENSITY;
    let row = ("    Intensity:", knob);
    knob_row(ui, (&mut *world, id), row, vc, range);
    let s = &vc.surface_cache;
    if let Some(quality) = quality_row(ui, "Surface Cache Quality", s.quality) {
        if let Some(mut c) = world.post_processing_mut(id) {
            surface_cache::set_quality(&mut c, quality);
        }
    }
    if s.quality == EffectQuality::Custom {
        draw_custom(ui, world, id, s);
    }
}

fn told(set: Result<(), String>) {
    crate::report::failed("setting the surface cache", set);
}

fn draw_custom(ui: &mut egui::Ui, world: &mut rusty_ecs::World, id: u32, s: &SurfaceCache) {
    type Set = fn(&mut PostProcessingComponent, u32);
    let span = Quality::PATCH_SIZE;
    let (label, range) = ("    Patch Size:", span.least..=span.most);
    slider_row(
        ui,
        (&mut *world, id),
        label,
        s.patch_size,
        range,
        |vc, v| {
            told(surface_cache::set_patch_size(vc, v.into()));
        },
    );
    let rows: [(&str, u32, _, Set); 3] = [
        ("    Rings:", s.rings, Quality::RINGS, |vc, n| {
            told(surface_cache::set_rings(vc, n.into()));
        }),
        ("    Rays:", s.rays, Quality::RAYS, |vc, n| {
            told(surface_cache::set_rays(vc, n.into()));
        }),
        (
            "    Resolution Divisor:",
            s.resolution_divisor,
            Quality::RESOLUTION_DIVISOR,
            |vc, n| {
                told(surface_cache::set_resolution_divisor(vc, n.into()));
            },
        ),
    ];
    for (label, value, span, set) in rows {
        count_row(ui, (&mut *world, id), label, value, span.counts(), set);
    }
}
