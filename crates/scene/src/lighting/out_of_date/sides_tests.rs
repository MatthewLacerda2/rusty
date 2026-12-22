use super::watch_tests::{baked, row, whats};
use super::ChangeKind;
use crate::create::default_light;
use rusty_components::{LightComponent, LightMode, RenderFace};

#[test]
fn a_render_face_changed_since_the_bake_reports_its_mesh_changed() {
    let (mut scene, _) = baked();
    for face in [RenderFace::Back, RenderFace::Both] {
        scene.materials.get_mut("stone").unwrap().render_face = face;
        assert_eq!(whats(&scene), [row(ChangeKind::Mesh, "Floor", "changed")]);
    }
    scene.materials.get_mut("stone").unwrap().render_face = RenderFace::Front;
    assert_eq!(whats(&scene), []);
}

/// Its own light passes it and it takes no lightmap, though the bake reads no realtime light.
#[test]
fn a_light_put_on_a_baked_mesh_reports_it_changed() {
    let (mut scene, [floor, ..]) = baked();
    let light = LightComponent {
        mode: LightMode::Realtime,
        ..default_light()
    };
    scene.world.set_light(floor, Some(light));
    assert_eq!(whats(&scene), [row(ChangeKind::Mesh, "Floor", "changed")]);
}
