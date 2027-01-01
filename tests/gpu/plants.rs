//! A plant that names no ray mesh is hit as its own mesh's shape in whatever scene stands: after a
//! load, beside an additive scene's plant of the same mesh name, and after Stop.

use rusty::dev::harness::Harness;
use rusty::scene::create::{create_entity, Primitive};
use rusty::scene::{MaterialAsset, Scene};

/// Saves a scene of one plant, its mesh named `crown` in every one, `size` metres of leaves.
fn file(dir: &std::path::Path, name: &str, size: f32) -> String {
    let mut scene = Scene::new();
    let leaf = MaterialAsset {
        render_mode: rusty::components::RenderMode::Cutout,
        transmission: 0.5,
        ..MaterialAsset::default()
    };
    scene.materials.insert("leaf".into(), leaf);
    let (vertices, indices) = rusty::components::mesh::primitives::generate_box(size, size, size);
    let crown = rusty::components::mesh::MeshData {
        positions: vertices.iter().map(|v| v.position).collect(),
        indices,
        ..Default::default()
    };
    scene.define_mesh("crown", crown).unwrap();
    let id = create_entity(&mut scene, name, Some(Primitive::Box));
    let fresh = rusty::scene::mesh_library::resolve_shared(&scene, "crown").unwrap();
    rusty::scene::mesh_library::put_shared(&mut scene, id, fresh);
    let worn = rusty::components::MaterialComponent::new("leaf");
    scene.world.set_material(id, Some(worn));
    scene.world.set_static(id, true);
    let path = rusty::core::paths::to_slash(&dir.join(format!("{name}.scene")));
    rusty::edit::save_to_file(&scene, &path).unwrap();
    path
}

/// How tall each plant's shape is, lowest first; `None` without an adapter.
fn heights(h: &mut Harness) -> Option<Vec<f32>> {
    let world = h.world.clone();
    let Some(r) = h.renderer() else {
        assert!(!rusty::render::gpu_required(), "RUSTY_REQUIRE_GPU=1");
        return None;
    };
    let world = world.borrow();
    let scene = world.scene().borrow();
    let mut tall = rusty::render::rays::probe::stand_in_heights(r, &scene);
    tall.sort_by(f32::total_cmp);
    Some(tall)
}

fn near(found: &[f32], want: &[f32]) -> bool {
    let close = |(f, w): (&f32, &f32)| (f - w * 0.85).abs() < 0.05 * w;
    found.len() == want.len() && found.iter().zip(want).all(close)
}

#[test]
fn a_load_an_additive_scene_and_stop_each_leave_the_right_shapes() {
    let dir = crate::temp::dir().join("plants");
    std::fs::create_dir_all(&dir).unwrap();
    let (oak, elm) = (file(&dir, "oak", 2.0), file(&dir, "elm", 6.0));
    let mut h = Harness::new(dir.join("run"), "");
    let eval = |h: &mut Harness, line: &str| {
        h.world.borrow().script_manager().eval(line).unwrap();
        h.step(2);
    };
    h.step(1);
    eval(&mut h, &format!("Scene.Load('{oak}')"));
    let Some(loaded) = heights(&mut h) else {
        return;
    };
    assert!(near(&loaded, &[2.0]), "{loaded:?}");
    eval(&mut h, &format!("Scene.Load('{elm}', 'Additive')"));
    let both = heights(&mut h).unwrap();
    assert!(near(&both, &[2.0, 6.0]), "{both:?}");
    eval(&mut h, &format!("Scene.Unload('{elm}')"));
    let left = heights(&mut h).unwrap();
    assert!(near(&left, &[2.0]), "{left:?}");
    eval(&mut h, &format!("Scene.Load('{elm}')"));
    let other = heights(&mut h).unwrap();
    assert!(near(&other, &[6.0]), "{other:?}");

    // Play's edits, then Stop.
    let world = h.world.clone();
    let snapshot = {
        let world = world.borrow();
        let mut scene = world.scene().borrow_mut();
        let snapshot = rusty::edit::snapshot::SceneSnapshot::capture(&scene);
        scene.materials.get_mut("leaf").unwrap().transmission = 0.0;
        snapshot
    };
    let fence = heights(&mut h).unwrap();
    assert!(fence.is_empty(), "{fence:?}");
    snapshot.restore(&mut world.borrow().scene().borrow_mut());
    let stopped = heights(&mut h).unwrap();
    assert!(near(&stopped, &[6.0]), "{stopped:?}");
}
