use super::watch_tests::{bake, baked, row, whats};
use super::{ChangeKind, Watch};
use crate::Scene;
use rusty_components::{MaterialAsset, RenderMode};

#[test]
fn a_recoloured_vertex_reports_its_mesh_changed_and_its_alpha_alone_does_not() {
    let (mut scene, [floor, ..]) = baked();
    let paint = |scene: &mut Scene, color| {
        let mut mesh = scene.world.mesh_mut(floor).unwrap();
        let painted: Vec<_> = mesh.vertices.iter().map(|v| v.with_color(color)).collect();
        mesh.vertices = painted.into();
        mesh.revision = rusty_components::MeshRevision::next();
    };
    paint(&mut scene, [255, 255, 255, 0]);
    assert_eq!(whats(&scene), []);
    paint(&mut scene, [255, 0, 0, 255]);
    assert_eq!(whats(&scene), [row(ChangeKind::Mesh, "Floor", "changed")]);
}

/// A mesh's vertices are hashed once a revision, so one written without a new revision goes
/// unseen: a material's edit, each frame of a slider's drag, reads the kept hash.
#[test]
fn a_material_edit_reads_no_vertex_again() {
    for mode in [RenderMode::Transparent, RenderMode::Cutout] {
        let (mut scene, [floor, ..]) = baked();
        scene.materials.get_mut("stone").unwrap().render_mode = mode;
        bake(&mut scene);
        let watch = Watch::default();
        assert!(watch.out_of_date(&scene).is_empty());
        let mut mesh = scene.world.mesh_mut(floor).unwrap();
        let mut vertices = mesh.vertices.to_vec();
        (vertices[0].color[3], vertices[0].tex_coords[0]) = (7, 0.25);
        mesh.vertices = vertices.into();
        drop(mesh);
        let other = MaterialAsset::default();
        scene.materials.insert("other".into(), other);
        assert!(watch.out_of_date(&scene).is_empty(), "{mode:?}");
        assert!(!scene.lighting_out_of_date().is_empty(), "{mode:?}");
    }
}
