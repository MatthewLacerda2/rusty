//! Pieces of a streamed world: one that is in blocks and bounces, one that is out does neither.

use super::*;

/// The sunlit side's middle, which a piece holds: with it out, the wall across is lit by less.
fn piece(scene: &mut Scene) -> u32 {
    if let Some(id) = scene.find_entity_by_name("sunlit") {
        scene.world.transform_mut(id).unwrap().position.y = -500.0;
    }
    let at = Vec3::new(HALF + 0.1, TALL / 2.0, -20.0);
    ssil::block(
        scene,
        "piece",
        (at, Vec3::new(0.2, TALL, 60.0)),
        [0.8, 0.3, 0.3],
    )
}

fn joins(scene: &mut Scene) -> u32 {
    scene.open_loaded(None);
    let settings = scene.settings();
    let id = piece(scene);
    scene.join_loaded(
        None,
        "piece.scene".into(),
        settings,
        &[id],
        Default::default(),
    )
}

#[test]
fn gpu_a_piece_bounces_and_blocks_from_the_frames_it_joins_until_it_leaves() {
    let Some(mut r) = renderer() else {
        return;
    };
    let mut scene = street();
    let (cam, p) = (down(0.0), on_wall(-20.0));
    let look = |r: &mut Renderer, view: &mut RenderView, scene: &Scene, n| {
        frames(r, view, scene, &cam, n);
        let (light, share) = taken(r, view, &cam, p);
        assert!(share > 0.95, "{share}");
        light.x
    };
    let mut view = wide(&r);
    let handle = joins(&mut scene);
    let held = look(&mut r, &mut view, &scene, LONG);
    scene.unload_scene(handle).expect("unloaded");
    look(&mut r, &mut view, &scene, 1);
    let rebuilt = r.frame_counters.ray_tree_rebuilds;
    let gone = look(&mut r, &mut view, &scene, 90);
    joins(&mut scene);
    let back = look(&mut r, &mut view, &scene, LONG);
    let mut never = street();
    piece(&mut never);
    let id = never.find_entity_by_name("piece").unwrap();
    never.destroy_entity(id);
    let mut fresh = wide(&r);
    let never = look(&mut r, &mut fresh, &never, LONG);
    eprintln!("[surface cache] a piece in {held}, out {gone}, back {back}, never in {never}");
    assert_eq!(rebuilt, 1, "the tree follows at once");
    assert!(held > 3.0 * never, "{held} and {never}");
    let left = (gone - never) / (held - never);
    assert!(
        left.abs() < 0.08,
        "{left} of it is left a second and a half on"
    );
    assert!((back / held - 1.0).abs() < 0.1, "all of it is back");
}

/// Under the cache of the World it joins: a piece has no volume that says so.
#[test]
fn gpu_a_piece_s_mesh_trees_are_built_in_its_warm_up_not_on_the_frame_it_joins() {
    let Some(mut r) = renderer() else {
        return;
    };
    let mut scene = street();
    let mut view = wide(&r);
    frames(&mut r, &mut view, &scene, &down(0.0), 2);
    let mut alone = Scene::new();
    alone.flat_ambient();
    let ball = |s: &mut Scene| {
        let id = rusty_scene::create::create_entity(s, "ball", Some(Primitive::Sphere));
        s.world.set_static(id, true);
    };
    ball(&mut alone);
    let sparse = r#"{"entities": [], "next_entity_id": 1, "selected_entity_id": null}"#;
    let mut data = rusty_scene::parse_scene_text(sparse, "piece.scene").expect("a sparse scene");
    data.entities = alone.world.collect_entities();
    let mut warming = crate::warm::Warming::plan(&data);
    while r.warm_step(&data, &mut warming) {}
    ball(&mut scene);
    frames(&mut r, &mut view, &scene, &down(0.0), 1);
    let c = &r.frame_counters;
    assert_eq!((c.ray_tree_rebuilds, c.ray_mesh_builds), (1, 0));
}
