use std::collections::BTreeMap;
use std::sync::mpsc::{channel, TryRecvError};

use crate::gpu::pipelines::render_face_tests::{asset, card, frame};
use crate::Renderer;
use rusty_components::RenderFace;
use rusty_shadergen::recipe::{BlockSel, ParamValue, PassKind, ShaderRecipe};
use rusty_shadergen::{bake_recipe, engine_shader_dir};

pub(super) fn bake(dir: &str, name: &str) {
    let color = ParamValue::Vector(vec![0.0, 0.0, 1.0]);
    let recipe = ShaderRecipe {
        pass: PassKind::Surface,
        name: name.into(),
        blocks: vec![BlockSel {
            id: "tint".into(),
            params: BTreeMap::from([("color".to_string(), color)]),
        }],
    };
    bake_recipe(&recipe, engine_shader_dir(), dir).expect("bake succeeds");
}

pub(super) fn renderer(tag: &str) -> Option<(Renderer, String)> {
    let dir = rusty_test_support::temp::dir().join(format!("rusty_ahead_{tag}"));
    std::fs::create_dir_all(&dir).unwrap();
    let dir = dir.to_str().unwrap().to_owned();
    let mut r = crate::test_gpu::headless_or_skip(16, 16)?;
    r.surface_shaders.set_dirs(vec![dir.clone()]);
    Some((r, dir))
}

/// Compiles `name` ahead, `between` running once the worker began, and settles it.
fn ahead(r: &mut Renderer, name: &str, between: impl FnOnce()) {
    let names = std::iter::once(name.to_owned());
    let shaders = &mut r.surface_shaders;
    let mut compiling = shaders.compile_ahead(&r.device, names).expect("unbuilt");
    between();
    while !shaders.install_ahead(&mut compiling, name) {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

#[test]
fn gpu_a_shader_compiled_ahead_is_not_built_by_its_first_draw() {
    let Some((mut r, dir)) = renderer("once") else {
        return;
    };
    bake(&dir, "blue");
    ahead(&mut r, "blue", || ());
    ahead(&mut r, "missing", || ());
    let id = r.surface_shaders.pipeline_id(&r.device, Some("blue"));
    assert_ne!(id, super::STANDARD);
    let missing = r.surface_shaders.pipeline_id(&r.device, Some("missing"));
    assert_eq!(missing, super::STANDARD, "a failure stands, said once");
    assert_eq!(r.surface_shaders.builds(), 0, "neither compiled in a frame");
    let again = std::iter::once("blue".to_owned());
    assert!((r.surface_shaders.compile_ahead(&r.device, again)).is_none());
}

/// The few objects of a first-person weapon's camera, which starts from a depth prepass.
#[test]
fn gpu_a_warmed_shader_builds_nothing_for_a_camera_of_few_objects() {
    let Some((mut r, dir)) = renderer("few") else {
        return;
    };
    r.surface_shaders.warm();
    // The standard's own, which a window warms too.
    r.prepass_pipeline.twins().for_each(|p| _ = p.get());
    bake(&dir, "blue");
    // Or the first frame finds the bake in the write log and compiles it again.
    r.surface_shaders.refresh();
    ahead(&mut r, "blue", || ());
    let faces = [(RenderFace::Front, 1.0), (RenderFace::Front, -1.0)];
    for (face, x) in faces.into_iter().chain([(RenderFace::Both, 1.0)]) {
        let (mut scene, cam) = card(face, true, false);
        let id = scene.world.find_by_name("Card").expect("the card");
        scene.world.transform_mut(id).unwrap().scale.x = x;
        // The standard shader's pipelines, and the frame's own.
        let plain = frame(&mut r, &scene, &cam);
        asset(&mut scene, id).shader = Some("blue".into());
        let blue = frame(&mut r, &scene, &cam);
        assert!(plain != blue, "control: {face:?} {x} draws the shader");
        let c = r.frame_counters;
        assert_eq!(c.primed_passes, u32::from(r.priming_recommended));
        assert_eq!(c.ops.pipelines_built, 0, "{face:?} {x}");
    }
}

/// A second load replaces the first in a frame, which waits for one build, not the list.
#[test]
fn gpu_a_load_dropped_while_its_shaders_compile_leaves_the_rest() {
    let Some((r, dir)) = renderer("dropped") else {
        return;
    };
    let names = ["a", "b", "c", "d"];
    names.iter().for_each(|name| bake(&dir, name));
    let names = names.iter().map(|name| (*name).to_owned());
    let mut compiling = (r.surface_shaders.compile_ahead(&r.device, names)).expect("unbuilt");
    let rx = std::mem::replace(&mut compiling.rx, channel().1);
    drop(compiling);
    assert!(rx.try_iter().count() < 4, "the list was worked off");
    assert_eq!(
        rx.try_recv().err(),
        Some(TryRecvError::Disconnected),
        "ended"
    );
}

#[test]
fn gpu_a_shader_rewritten_while_it_compiled_is_left_to_its_first_draw() {
    let Some((mut r, dir)) = renderer("rewritten") else {
        return;
    };
    bake(&dir, "blue");
    ahead(&mut r, "blue", || bake(&dir, "blue"));
    assert!(
        !r.surface_shaders.is_built("blue"),
        "it may hold the old file"
    );
    r.surface_shaders.pipeline_id(&r.device, Some("blue"));
    assert_eq!(r.surface_shaders.builds(), 1);
}

/// The module is valid; only building `fs_main`'s pipeline finds the binding no layout has.
#[test]
fn gpu_a_shader_whose_pipeline_fails_falls_back_before_a_frame_draws_it() {
    let Some((mut r, dir)) = renderer("unbound") else {
        return;
    };
    bake(&dir, "blue");
    let path = format!("{dir}/blue.wgsl");
    let baked = std::fs::read_to_string(&path).unwrap();
    let lit = "-> @location(0) vec4<f32> {\n    return shaded(in);";
    let read = "-> @location(0) vec4<f32> {\n    return shaded(in) * unbound;";
    assert_eq!(baked.matches(lit).count(), 1, "`fs_main`'s body moved");
    let unbound = "\n@group(0) @binding(99) var<uniform> unbound: f32;\n";
    std::fs::write(&path, baked.replace(lit, read) + unbound).unwrap();
    let id = r.surface_shaders.pipeline_id(&r.device, Some("blue"));
    assert_eq!(id, super::STANDARD);
}
