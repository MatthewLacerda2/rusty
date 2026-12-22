//! The VRAM check behind the button and behind a script's `GenerateAsync`.

use super::async_tests::{frame, open_editor_in};
use super::{start, PRESSED};
use rusty_dev::bake::lightmap::backend::pretend::busy_gpu;
use rusty_edit::authoring::{primitive_mesh_component, Primitive};
use rusty_scene::Scene;
use rusty_script::scripting::ConsoleLogs;

/// A mesh to lightmap: with none, no memory is checked.
fn floor(scene: &mut Scene) {
    let id = scene.add_entity("Floor".into());
    let mesh = primitive_mesh_component(Primitive::Plane);
    scene.world.set_mesh(id, mesh);
    scene.world.set_static(id, true);
}

#[test]
fn gpu_past_the_free_vram_a_scripts_bake_reads_refused_and_its_flag_starts_it() {
    if !busy_gpu() {
        return;
    }
    let (s, mut editor) = open_editor_in("lightmapper_async");
    let mut console = ConsoleLogs::new();
    let scene = s.world().scene().clone();
    floor(&mut scene.borrow_mut());
    s.eval("Lighting.GenerateAsync()").unwrap();
    frame(&mut editor, &mut scene.borrow_mut(), &mut console);
    assert!(editor.dev.lightmap_bake.is_none());
    let status = "local b = Lighting.GetBakeStatus() return b.state .. ' ' .. b.message";
    let said = s.eval(status).unwrap();
    assert!(
        said.starts_with("refused") && said.contains("ignoreVramWarning = true"),
        "{said}"
    );
    s.eval("Lighting.GenerateAsync{ ignoreVramWarning = true }")
        .unwrap();
    frame(&mut editor, &mut scene.borrow_mut(), &mut console);
    assert!(editor.dev.lightmap_bake.is_some(), "{:?}", console.messages);
}

#[test]
fn gpu_the_button_past_the_free_vram_bakes_and_names_its_tracer() {
    if !busy_gpu() {
        return;
    }
    let (s, mut editor) = open_editor_in("lightmapper_button");
    let mut console = ConsoleLogs::new();
    let scene = s.world().scene().clone();
    floor(&mut scene.borrow_mut());
    start(&mut editor, &mut scene.borrow_mut(), &mut console, PRESSED);
    assert!(editor.dev.lightmap_bake.is_some(), "{:?}", console.messages);
    let said = &console.messages.last().expect("a line").0;
    assert!(said.contains("lightmapper GPU"), "{said}");
}
