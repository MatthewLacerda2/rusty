use super::watch_tests::{baked, row, whats};
use super::ChangeKind;
use crate::Scene;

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
