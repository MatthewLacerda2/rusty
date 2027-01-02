//! A mesh's small-object cull and its level of detail from Lua: `Component.Get` reports the default
//! for a setting the file leaves out, as `Mesh.Get*` does, so a script compares it
//! without a nil check.

use std::cell::RefCell;
use std::rc::Rc;

use rusty::scene::Scene;

use crate::play::{playing, run};

#[test]
fn component_get_reads_an_unset_cull_as_zero_like_mesh_get() {
    let scene = Rc::new(RefCell::new(Scene::new()));
    let mut game = playing(scene.clone(), 1.0);
    run(&mut game, 1);
    let eval = |line: &str| game.script_manager().eval(line);
    let read = eval(
        r#"can = Scene.CreateEntity("Can", "Cylinder")
        local m = Component.Get(can, "Mesh")
        local before = m.max_draw_distance .. " " .. m.min_screen_size
        Mesh.SetMaxDrawDistance(can, 30)
        local after = Component.Get(can, "Mesh").max_draw_distance
        return before .. " " .. after .. " " .. Mesh.GetMinScreenSize(can)"#,
    )
    .unwrap();
    assert_eq!(read, "0.0 0.0 30.0 0.0");
}

#[test]
fn a_mesh_is_held_to_a_level_and_biased_from_lua() {
    let scene = Rc::new(RefCell::new(Scene::new()));
    let mut game = playing(scene.clone(), 1.0);
    run(&mut game, 1);
    let eval = |line: &str| game.script_manager().eval(line).unwrap();
    eval(
        r#"can = Scene.CreateEntity("Can", "Cylinder")
        empty = Scene.CreateEntity("Empty")
        function both(id) return Mesh.GetForceMeshLod(id) .. " " .. Mesh.GetMeshLodBias(id) end
        function fields()
            local m = Component.Get(can, "Mesh")
            return m.force_mesh_lod .. " " .. m.mesh_lod_bias
        end"#,
    );
    assert_eq!(eval("return both(empty)"), "-1 1.0");
    assert_eq!(eval("return both(can) .. ' ' .. fields()"), "-1 1.0 -1 1.0");
    eval("Mesh.SetForceMeshLod(can, 2) Mesh.SetMeshLodBias(can, 0.5)");
    assert_eq!(eval("return both(can) .. ' ' .. fields()"), "2 0.5 2 0.5");
    eval("Mesh.SetForceMeshLod(can, 99) Mesh.SetMeshLodBias(can, -3)");
    assert_eq!(eval("return both(can)"), "7 0.0");
    eval("Component.Set(can, 'Mesh', { force_mesh_lod = -5, mesh_lod_bias = 2 })");
    assert_eq!(eval("return both(can)"), "-1 2.0");
    eval("Mesh.SetForceMeshLod(empty, 2)");
    assert_eq!(eval("return both(empty)"), "-1 1.0");
}
