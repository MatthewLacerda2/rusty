//! The function `docs/api/Assets.md` gives for breaking a model made to break, run as written.

use std::cell::RefCell;
use std::rc::Rc;

use glam::{Quat, Vec3};

use super::assets::manager;
use rusty_edit::asset_instance::instantiate_asset;
use rusty_scene::Scene;

fn documented() -> String {
    let page = include_str!("../../../../../docs/api/Assets.md");
    let from = page.find("local function breakApart").unwrap();
    let block = &page[from..];
    block[..block.find("```").unwrap()].to_string()
}

#[test]
fn the_documented_function_leaves_every_piece_on_and_where_it_stood() {
    let path = rusty_test_support::temp::dir().join("rusty_3209_break.glb");
    let committed = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../games/topple/assets/models/vase.glb"
    );
    std::fs::copy(committed, &path).unwrap();
    let mut raw = Scene::new();
    let reference = format!("{}::Vase", path.display());
    let at = Vec3::new(3.0, 1.0, -2.0);
    let vase = instantiate_asset(&mut raw, &reference, None, at).unwrap();
    {
        let mut t = raw.world.transform_mut(vase).unwrap();
        t.rotation = Quat::from_rotation_y(1.0) * Quat::from_rotation_x(0.5);
        t.scale = Vec3::splat(2.0);
    }
    let pieces = raw.world.children(vase);
    assert_eq!(pieces.len(), 10);
    let pose = |scene: &Scene, id: u32| {
        let w = &scene.world;
        (
            w.world_position(id),
            w.world_rotation(id),
            w.lossy_scale(id),
        )
    };
    let before: Vec<_> = pieces.iter().map(|&id| pose(&raw, id)).collect();

    let scene = Rc::new(RefCell::new(raw));
    let lua = format!("{}breakApart({vase})", documented());
    manager(&scene).exec(&lua).unwrap();

    let scene = scene.borrow();
    assert!(!scene.world.is_active_in_hierarchy(vase));
    for (&id, was) in pieces.iter().zip(before) {
        assert!(scene.world.is_active_in_hierarchy(id), "{id}");
        assert_eq!(scene.world.parent_id(id), None);
        let now = pose(&scene, id);
        assert!(now.0.abs_diff_eq(was.0, 1e-4), "{id}: {now:?} {was:?}");
        assert!(now.1.angle_between(was.1) < 1e-3, "{id}: {now:?} {was:?}");
        assert!(now.2.abs_diff_eq(was.2, 1e-4), "{id}: {now:?} {was:?}");
    }
}
