//! The unsaved mark of a recorded scene file: clean until a write that its document reads.

use crate::Scene;

fn recorded() -> (Scene, u32) {
    let mut scene = Scene::new();
    let id = scene.add_entity("Crate".into());
    scene.record_disk_text("a.scene", "text".into());
    (scene, id)
}

#[test]
fn a_recorded_file_reads_clean_until_an_entity_it_saves_is_written() {
    let (mut scene, id) = recorded();
    assert!(!scene.edited_since_recorded("a.scene"));
    scene.selected_entity_id = Some(id);
    assert!(
        !scene.edited_since_recorded("a.scene"),
        "the selection is no edit"
    );
    scene.world.transform_mut(id).expect("live").position.x = 3.0;
    assert!(scene.edited_since_recorded("a.scene"));
    assert!(
        scene.edited_since_recorded("a.scene"),
        "it stays until the next record"
    );
    scene.record_disk_text("a.scene", "saved".into());
    assert!(!scene.edited_since_recorded("a.scene"));
}

#[test]
fn a_spawn_a_despawn_and_a_scene_setting_each_read_edited() {
    let (mut scene, id) = recorded();
    scene.add_entity("New".into());
    assert!(scene.edited_since_recorded("a.scene"));
    let (mut scene, _) = recorded();
    scene.world.despawn(id);
    assert!(scene.edited_since_recorded("a.scene"));
    let (mut scene, _) = recorded();
    scene.fog.density += 1.0;
    assert!(scene.edited_since_recorded("a.scene"));
    let (mut scene, _) = recorded();
    scene.materials.insert("m".into(), Default::default());
    assert!(scene.edited_since_recorded("a.scene"));
}

#[test]
fn no_record_reads_edited_and_a_partial_rewrite_keeps_an_edit() {
    let (mut scene, id) = recorded();
    assert!(scene.edited_since_recorded("other.scene"));
    scene.world.set_name(id, "Renamed".into());
    scene.rerecord_disk_text("a.scene", "lighting".into(), true);
    assert!(
        scene.edited_since_recorded("a.scene"),
        "the rename is still unsaved"
    );
    scene.record_disk_text("a.scene", "saved".into());
    scene.rerecord_disk_text("a.scene", "lighting".into(), true);
    assert!(!scene.edited_since_recorded("a.scene"));
}
