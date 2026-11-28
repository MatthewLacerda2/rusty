use glam::Vec3;

use super::super::{LightmapEntry, LightmapSet};
use crate::create::default_light;
use crate::Scene;
use rusty_components::{LightComponent, LightMode, LightType};

fn lamp(scene: &mut Scene, x: f32) -> u32 {
    let id = scene.add_entity("Lamp".to_string());
    if let Some(mut t) = scene.world.transform_mut(id) {
        t.position = Vec3::X * x;
    }
    let light = LightComponent {
        light_type: LightType::Point,
        mode: LightMode::Mixed,
        cast_shadows: true,
        range: 5.0,
        ..default_light()
    };
    scene.world.set_light(id, Some(light));
    id
}

/// A base lit on channel 0 by a lamp at the origin and holding one page, then `b` joined
/// beside it with a lamp at `x` on channel 0 and a floor on a page of its own.
fn two_scenes(x: f32) -> (Scene, u32, [u32; 3]) {
    let mut scene = Scene::new();
    let near = lamp(&mut scene, 0.0);
    scene.lightmaps.pages = vec!["a.ktx2".into()];
    scene.lightmaps.channels.insert(near, 0);
    let settings = scene.settings();
    let (far, floor) = (lamp(&mut scene, x), scene.add_entity("Floor".into()));
    let b = scene.join_loaded(
        None,
        "b.scene".into(),
        settings,
        &[far, floor],
        Default::default(),
    );
    let mut incoming = LightmapSet {
        pages: vec!["b.ktx2".into()],
        ..LightmapSet::default()
    };
    incoming.channels.insert(far, 0);
    incoming.insert(LightmapEntry {
        entity: floor,
        page: 0,
        scale_offset: [1.0, 1.0, 0.0, 0.0],
    });
    let clashes = scene.join_lightmaps(b, incoming);
    assert_eq!(clashes.is_empty(), x >= 10.0, "{clashes:?}");
    (scene, b, [near, far, floor])
}

#[test]
fn an_additive_scene_s_lightmaps_join_and_an_unload_takes_them_out() {
    let (mut scene, b, [_, far, floor]) = two_scenes(20.0);
    assert_eq!(scene.lightmaps.get(floor).map(|e| e.page), Some(1));
    assert_eq!(
        scene.lightmaps.mask_channel(far),
        Some(0),
        "apart: no clash"
    );
    assert_eq!(scene.scene_lightmaps(Some(b)).pages, ["b.ktx2"]);
    assert_eq!(scene.scene_lightmaps(Some(0)).pages, ["a.ktx2"]);
    scene.unload_scene(b).unwrap();
    assert_eq!(scene.lightmaps.pages, ["a.ktx2"]);
    assert!(scene.lightmaps.get(floor).is_none() && scene.lightmaps.mask_channel(far).is_none());
}

#[test]
fn the_later_of_two_overlapping_lights_on_one_channel_draws_live_without_its_mask() {
    let (scene, _, [near, far, _]) = two_scenes(3.0);
    assert_eq!(
        scene.lightmaps.mask_channel(near),
        Some(0),
        "the earlier keeps it"
    );
    assert_eq!(
        scene.lightmaps.mask_channel(far),
        None,
        "the later loses it"
    );
    assert_eq!(
        scene.lightmaps.baked_mode(far, LightMode::Mixed),
        LightMode::Mixed,
        "still drawn live: no page holds its direct light"
    );
    assert!(!scene.lightmaps.bakes_direct(far));
}

/// `name`'s scene joined with one entity on a page of its own.
fn join_one(scene: &mut Scene, name: &str) -> (u32, u32) {
    let settings = scene.settings();
    let floor = scene.add_entity(name.into());
    let handle = scene.join_loaded(
        None,
        format!("{name}.scene"),
        settings,
        &[floor],
        Default::default(),
    );
    let mut set = LightmapSet {
        pages: vec![format!("{name}.ktx2")],
        ..LightmapSet::default()
    };
    set.insert(LightmapEntry {
        entity: floor,
        page: 0,
        scale_offset: [1.0, 1.0, 0.0, 0.0],
    });
    scene.join_lightmaps(handle, set);
    (handle, floor)
}

#[test]
fn the_scene_an_unload_leaves_keeps_its_own_handle_for_the_next_join() {
    let (mut scene, b, [_, _, floor]) = two_scenes(20.0);
    scene.unload_scene(0).unwrap();
    assert_eq!(scene.lightmaps.pages, ["b.ktx2"]);
    let (c, _) = join_one(&mut scene, "c");
    assert_eq!(scene.scene_lightmaps(Some(b)).pages, ["b.ktx2"]);
    assert_eq!(scene.lightmaps.part_of_page(0), Some(b), "b's page is b's");
    scene.unload_scene(b).unwrap();
    assert_eq!(scene.lightmaps.pages, ["c.ktx2"], "b's pages leave with it");
    assert!(scene.lightmaps.get(floor).is_none());
    assert_eq!(scene.scene_lightmaps(Some(c)).pages, ["c.ktx2"]);
}
