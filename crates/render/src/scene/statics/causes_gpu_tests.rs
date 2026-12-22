use std::sync::Arc;

use glam::IVec3;

use super::tests::{holds, rows, statics, PROPS};
use crate::scene::fixture::{frame, RES};
use crate::Renderer;
use rusty_components::{MaterialComponent, RenderMode};
use rusty_scene::Scene;

type Edit = fn(&mut Scene, u32);

const DROPS_ITS_ROW: [(&str, Edit); 8] = [
    ("transform", |s, id| {
        s.world.transform_mut(id).unwrap().position.y = 0.5
    }),
    ("material", |s, id| {
        let red = MaterialComponent::new("red".to_string());
        s.world.set_material(id, Some(red));
    }),
    ("mesh", |s, id| {
        let mut mesh = s.world.mesh_mut(id).unwrap();
        mesh.vertices_mut()
            .iter_mut()
            .for_each(|v| v.position[1] *= 1.5);
    }),
    ("draw distance", |s, id| {
        s.world.mesh_mut(id).unwrap().max_draw_distance = 0.5
    }),
    ("layer", |s, id| _ = s.world.set_layer(id, 5)),
    ("static flag", |s, id| _ = s.world.set_static(id, false)),
    ("active", |s, id| _ = s.world.set_active(id, false)),
    ("destroy", |s, id| s.world.despawn(id)),
];

#[test]
fn gpu_each_change_drops_the_changed_objects_row_and_no_other() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    for (cause, edit) in DROPS_ITS_ROW {
        let mut scene = statics();
        let changed = scene.world.ids_with_mesh()[6];
        frame(&mut r, &scene);
        let before = rows(&r, &scene);
        assert_eq!(before.len() as u32, PROPS * 4 / 5, "all but the glass");
        let poses =
            |r: &Renderer, s: &Scene| Arc::clone(&r.retained.scene(s.id()).unwrap().statics.poses);
        let built = poses(&r, &scene);
        frame(&mut r, &scene);
        assert_eq!(rows(&r, &scene), before, "an idle frame");
        edit(&mut scene, changed);
        frame(&mut r, &scene);
        let left: Vec<u32> = before.iter().copied().filter(|&id| id != changed).collect();
        assert_eq!(rows(&r, &scene), left, "{cause}");
        assert!(
            Arc::ptr_eq(&built, &poses(&r, &scene)),
            "{cause}: nothing rebuilt"
        );
        holds(&mut r, &scene, cause);
    }
}

#[test]
fn gpu_what_moves_every_object_rebuilds_the_rows() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let mut scene = statics();
    frame(&mut r, &scene);
    let all = rows(&r, &scene);
    scene.shift_origin(IVec3::X);
    frame(&mut r, &scene);
    assert_eq!(rows(&r, &scene), all, "an origin shift");
    holds(&mut r, &scene, "an origin shift");
    scene.materials.get_mut("red").unwrap().render_mode = RenderMode::Transparent;
    frame(&mut r, &scene);
    assert!(rows(&r, &scene).len() < all.len(), "red is glass now");
    holds(&mut r, &scene, "a library edit");
    let settings = scene.settings();
    let joined = scene.join_loaded(None, "b.scene".into(), settings, &[], Default::default());
    let part = scene.world.ids_with_mesh().split_off(20);
    part.iter()
        .for_each(|&id| scene.move_to_scene(id, joined).unwrap());
    scene.unload_scene(joined).unwrap();
    frame(&mut r, &scene);
    assert!(rows(&r, &scene).iter().all(|id| !part.contains(id)));
    holds(&mut r, &scene, "a scene unload");
    scene.set_playing(true);
    let ids = scene.world.ids_with_mesh();
    ids.iter().for_each(|&id| scene.world.despawn(id));
    frame(&mut r, &scene);
    assert!(rows(&r, &scene).is_empty(), "destroyed in Play");
    holds(&mut r, &scene, "Play");
    // Stop puts the edited World back under the scene's own id.
    let mut stopped = statics();
    stopped.restore_id(scene.id());
    frame(&mut r, &stopped);
    assert_eq!(rows(&r, &stopped), all, "Stop");
    holds(&mut r, &stopped, "Stop");
}
