use super::watch_tests::{bake, baked, row, whats};
use super::ChangeKind;
use crate::create::default_light;
use rusty_components::{BlendMode, LightComponent, LightMode, RenderFace, RenderMode};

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

/// They decide how much of its emission a Transparent surface casts; an opaque one reads neither.
#[test]
fn a_blend_changed_since_the_bake_reports_its_mesh_changed() {
    let (mut scene, _) = baked();
    let changed = [row(ChangeKind::Mesh, "Floor", "changed")];
    for opaque in [true, false] {
        let stone = |s: &mut crate::Scene, blend, preserve| {
            let m = s.materials.get_mut("stone").unwrap();
            (m.blend_mode, m.preserve_specular) = (blend, preserve);
        };
        if !opaque {
            scene.materials.get_mut("stone").unwrap().render_mode = RenderMode::Transparent;
            bake(&mut scene);
        }
        for (blend, preserve) in [(BlendMode::Premultiply, true), (BlendMode::Alpha, false)] {
            stone(&mut scene, blend, preserve);
            assert_eq!(whats(&scene).is_empty(), opaque, "{blend:?}");
            assert!(opaque || whats(&scene) == changed);
        }
        stone(&mut scene, BlendMode::Alpha, true);
        assert_eq!(whats(&scene), []);
    }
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
