//! The post effects' completeness gate (`render::postfx::completeness`) over every layer, those
//! above `render` included: the authoring tables (`edit::authoring`), each effect's `Graphics.*`
//! registrar and its Inspector section, none listing an effect the renderer lacks. The gate's own
//! cases are `post_effect_cases`.
//!
//! guards: crates/postfx/src/, crates/render/src/postfx/, crates/components/src/rendering/
//! guards: crates/core/src/settings/graphics_options.rs, crates/edit/src/authoring/
//! guards: crates/script/src/api/graphics/, crates/editor/src/inspector/components/camera/

use rusty::edit::authoring::rendering::post_processing::authored;
use rusty::render::postfx::completeness::problems;

/// The Inspector's sections, by the effect each draws (both cards).
#[cfg(feature = "editor")]
fn sections() -> Vec<&'static str> {
    rusty::editor::inspector::components::camera::drawn_effects()
}

#[test]
fn every_effect_has_every_part_in_every_layer() {
    let api: Vec<&str> = rusty::script::api::graphics::effects::REGISTRARS
        .iter()
        .map(|(n, _)| *n)
        .collect();
    // Without the editor there is no card to check: every effect the renderer has
    // counts as drawn, so only the registrars are checked (and a missing one is
    // reported once, as a registrar).
    #[cfg(not(feature = "editor"))]
    let sections = rusty::render::postfx::completeness::effect_names();
    #[cfg(feature = "editor")]
    let sections = sections();
    let problems = problems(authored(), &api, &sections);
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
