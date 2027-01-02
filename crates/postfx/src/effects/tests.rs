use super::assemble::{bake_source, composite_source, import_path, BAKE, COMPOSITE};
use super::*;
use crate::fixture::own;
use crate::params::Gate;
use rusty_gpu::frame::graph::FrameResource::{self, Effect};
use rusty_gpu::shaders::ShaderRegistry;

#[test]
fn every_module_names_itself_by_its_path() {
    for module in own().iter().filter_map(|e| e.module) {
        let source =
            std::fs::read_to_string(format!("{}/{module}", rusty_shadergen::engine_shader_dir()))
                .unwrap();
        let directive = format!("#define_import_path {}", import_path(module));
        assert!(source.contains(&directive), "{module} lacks `{directive}`");
    }
}

#[test]
fn an_effect_with_functions_has_a_module_and_one_without_has_none() {
    for e in own().iter() {
        let functions = !e.composite.is_empty() || !e.grade.is_empty();
        assert_eq!(functions, e.module.is_some(), "{}", e.name);
    }
}

#[test]
fn the_assembled_composite_and_bake_compose_without_a_gpu() {
    let mut registry = ShaderRegistry::new(rusty_shadergen::engine_shader_dir());
    assemble::register_modules(own(), &mut registry);
    let composite = registry.compose_source(&composite_source(own()), COMPOSITE);
    let entries: Vec<&str> = composite
        .entry_points
        .iter()
        .map(|e| e.name.as_str())
        .collect();
    assert_eq!(entries, ["vs_fullscreen", "fs_composite"]);
    let bake = registry.compose_source(&bake_source(own()), BAKE);
    assert_eq!(bake.entry_points[0].name, "cs_bake");
}

/// As a crate above registers one: a scene pass that redraws, between depth of field and the meter,
/// and a composite function after the vignette's.
static ABOVE: &[PostEffect] = &[PostEffect {
    name: "above",
    owner: Owner::Volume,
    gate: Gate::NONE,
    history: History::Reads(|cx| cx.taa),
    module: Some("postfx/effects/vignette.wgsl"),
    composite: &[Composite {
        phase: Phase::Display,
        order: 15,
        function: "display",
        slots: 2,
        textures: &[],
        reads: &[],
        pack: |_, slots| slots[1][0] = 7.0,
    }],
    grade: &[],
    passes: &[Pass::Scene {
        order: 15,
        run: |_, _, _| {},
        touches: touches(&[FrameResource::Velocity], &[], &[Effect("above")]),
        redraws: Some(|slots| slots.get()),
    }],
}];

#[test]
fn an_effect_registered_from_above_takes_its_place_in_every_list() {
    let all: &'static Effects = Box::leak(Box::new(Effects::with(ABOVE)));
    let chain: Vec<&str> = all.chain().iter().map(|s| s.name).collect();
    assert_eq!(chain[..3], ["depth_of_field", "above", "motion_blur"]);
    let redraws: Vec<&str> = all.redraws().iter().map(|(_, name, _)| *name).collect();
    assert_eq!(redraws, ["depth_of_field", "above", "motion_blur"]);
    assert!(all.access().writes.contains(&Effect("above")));

    let placed: Vec<&str> = all.composite().iter().map(|p| p.effect.name).collect();
    assert!(placed.ends_with(&["vignette", "above", "film_grain"]));
    let cx = EffectCx {
        post: Default::default(),
        graphics: Default::default(),
        full: true,
    };
    let at = all.composite()[placed.len() - 2].offset;
    assert_eq!(all.composite_slots(&cx)[at + 1][0], 7.0);
    assert!(assemble::composite_source(all).contains(&format!("display(c, f, fx[{at}]")));

    let history = |taa| HistoryCx {
        effect: cx,
        ssil: false,
        surface_cache: false,
        taa,
        volumetric_fog: false,
    };
    assert!(all.read_history(&history(true)) && !all.read_history(&history(false)));
}
