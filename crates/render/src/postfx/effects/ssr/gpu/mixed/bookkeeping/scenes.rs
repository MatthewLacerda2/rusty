use super::super::super::fixture::place;
use super::super::streamed::checker;
use super::super::ABOVE;
use super::{wear, Still};
use rusty_asset::MapRef;
use rusty_components::particle::ParticleEmitterComponent;
use rusty_components::{CameraComponent, MaterialAsset, MaterialComponent, RenderTarget};
use rusty_scene::create::{create_entity, Primitive};

#[test]
fn gpu_an_additive_scene_joining_and_leaving_each_count_once() {
    let Some(mut s) = Still::new("book_joined") else {
        return;
    };
    let set = s.scene.settings();
    let id = create_entity(&mut s.scene, "Joined", Some(Primitive::Box));
    place(&mut s.scene, id, ABOVE * 2.0, glam::Vec3::ONE);
    let asset = MaterialAsset {
        base_color_map: Some(checker(128, "book_joined_piece")),
        ..Default::default()
    };
    s.scene.materials.insert("joined".into(), asset);
    let worn = Some(MaterialComponent::new("joined".to_string()));
    s.scene.world.set_material(id, worn);
    let base = Some("base.scene".to_string());
    let piece = (s.scene).join_loaded(base, "b.scene".into(), set, &[id], Default::default());
    assert_eq!(s.made(), (1, 1), "its map arrived");
    s.scene.unload_scene(piece).unwrap();
    s.scene.materials.remove("joined");
    assert_eq!(s.made(), (1, 2), "its material went, then its map");
}

#[test]
fn gpu_play_and_stop_make_nothing_again_but_what_play_changed() {
    let Some(mut s) = Still::new("book_play") else {
        return;
    };
    let edit = (*s.scene.materials).clone();
    s.scene.set_playing(true);
    assert_eq!(s.made(), (0, 0), "Play changes no map");
    wear(&mut s.scene, "cube", &checker(128, "book_play_other"));
    assert_eq!(s.made(), (1, 1), "a script's new map");
    // As a Stop puts the edit scene's document back: a new library, every cursor rewound.
    s.scene.set_playing(false);
    s.scene.materials = edit.into();
    s.scene.world.rewind_changes();
    assert_eq!(s.made(), (0, 1), "Stop puts the edit scene's back");
    assert_eq!(s.r.streaming.work().plans, 0, "with room, no plan is made");
}

#[test]
fn gpu_a_library_material_first_worn_gives_its_record_its_layers() {
    let Some(mut s) = Still::new("book_worn") else {
        return;
    };
    let mut asset = s.scene.materials["cube"].clone();
    asset.emissive = [0.0, 4.0, 0.0];
    s.scene.materials.insert("spare".into(), asset);
    s.made();
    let library = s.scene.materials.revision();
    let cube = s.scene.find_entity_by_name("Cube").unwrap();
    let worn = Some(MaterialComponent::new("spare".to_string()));
    s.scene.world.set_material(cube, worn);
    assert_eq!(s.made(), (0, 1), "a record took a slot");
    assert_eq!(s.scene.materials.revision(), library, "no library edit");
}

#[test]
fn gpu_a_live_emitter_and_a_texture_camera_make_nothing_again() {
    let Some(mut s) = Still::new("book_live") else {
        return;
    };
    let id = s.scene.add_entity("Smoke".to_string());
    let smoke = ParticleEmitterComponent {
        texture: Some(checker(32, "book_live_smoke")),
        ..Default::default()
    };
    s.scene.world.set_particles(id, Some(smoke));
    let id_pip = s.scene.add_entity("Pip".to_string());
    let pip = CameraComponent {
        target_texture: Some(RenderTarget::new("pip", 64, 64)),
        ..Default::default()
    };
    s.scene.world.set_camera(id_pip, Some(pip));
    wear(&mut s.scene, "cube", &MapRef::from("rt:pip"));
    s.frames(4);
    for _ in 0..5 {
        drop(s.scene.world.particles_mut(id));
        assert_eq!(s.frames(1), (0, 0));
    }
}
