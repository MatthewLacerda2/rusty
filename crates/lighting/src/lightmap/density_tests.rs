//! `BakeScene::density`: the edge the next bake gives a mesh, sized as `estimate` sizes it.

use glam::Vec3;

use super::*;
use rusty_asset::MapRef;
use rusty_components::ReceiveGi;
use rusty_scene::create::{primitive_mesh_component, Primitive};
use rusty_scene::lighting::settings::BakeSettings;
use rusty_scene::Scene;

/// A plane of `metres` a side, the primitive's 15 m grid scaled, named `Floor`.
fn floor(metres: f32) -> (Scene, u32) {
    let mut scene = Scene::new();
    let id = scene.add_entity("Floor".into());
    scene
        .world
        .set_mesh(id, primitive_mesh_component(Primitive::Plane));
    scene.world.transform_mut(id).unwrap().scale = Vec3::new(metres / 15.0, 1.0, metres / 15.0);
    scene.world.set_static(id, true);
    (scene, id)
}

fn no_maps(_: &MapRef, _: MapEncoding) -> Option<Vec3> {
    None
}

fn settings(texels_per_unit: f32) -> BakeSettings {
    BakeSettings {
        texels_per_unit,
        ..BakeSettings::default()
    }
}

fn edge(scene: &Scene, id: u32, texels_per_unit: f32) -> Density {
    BakeScene::density(scene, id, &settings(texels_per_unit))
}

#[test]
fn a_four_metre_floor_at_four_texels_a_metre_is_sixteen_texels() {
    let (scene, id) = floor(4.0);
    let d = edge(&scene, id, 4.0);
    assert_eq!(
        d,
        Density {
            edge: 16,
            clamped: false
        }
    );
}

#[test]
fn a_floor_at_scale_in_lightmap_zero_gets_no_lightmap() {
    let (mut scene, id) = floor(4.0);
    scene.world.mesh_mut(id).unwrap().scale_in_lightmap = 0.0;
    assert_eq!(edge(&scene, id, 4.0), Density::default());
}

#[test]
fn a_mesh_on_light_probes_gets_no_lightmap() {
    let (mut scene, id) = floor(4.0);
    scene.world.mesh_mut(id).unwrap().receive_gi = ReceiveGi::LightProbes;
    assert_eq!(edge(&scene, id, 4.0), Density::default());
}

#[test]
fn a_floor_past_the_page_is_held_at_its_cap_and_says_so() {
    let (scene, id) = floor(4000.0);
    let s = settings(4.0);
    let cap = max_map_edge(s.page());
    let d = BakeScene::density(&scene, id, &s);
    assert_eq!((d.edge, d.clamped), (cap, true));
}

#[test]
fn a_floor_smaller_than_the_minimum_reads_the_minimum() {
    let (scene, id) = floor(0.1);
    let d = edge(&scene, id, 4.0);
    assert_eq!((d.edge, d.clamped), (MIN_RESOLUTION, false));
}

#[test]
fn the_density_is_the_edge_the_bake_would_size() {
    let (scene, id) = floor(4.0);
    let s = settings(4.0);
    let bake = BakeScene::gather(&scene, &no_maps);
    let mesh = bake.meshes.iter().find(|m| m.entity == id).unwrap();
    let want = lightmap_size(mesh, 4.0 * mesh.scale_in_lightmap, max_map_edge(s.page()));
    assert_eq!(Some(BakeScene::density(&scene, id, &s).edge), want);
}
