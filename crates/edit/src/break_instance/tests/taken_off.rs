use glam::Vec3;

use super::{committed, named};
use crate::asset_instance::instantiate_asset;
use crate::serialize::{apply_scene_data, to_scene_data};
use rusty_scene::Scene;

#[test]
fn a_whole_that_took_its_breakable_off_keeps_it_off() {
    let path = committed("vase.glb", "rusty_3210_off.glb");
    for reference in [path.clone(), format!("{path}::Vase")] {
        let mut scene = Scene::new();
        instantiate_asset(&mut scene, &reference, None, Vec3::ZERO).unwrap();
        let vase = named(&scene, "Vase");
        scene.world.set_breakable(vase, None);
        let mut loaded = Scene::new();
        apply_scene_data(&mut loaded, to_scene_data(&scene));
        assert!(
            !loaded.world.has_breakable(named(&loaded, "Vase")),
            "{reference}"
        );
    }
}
