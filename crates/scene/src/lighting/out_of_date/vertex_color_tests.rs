use super::watch_tests::{bake, baked, row, whats};
use super::{ChangeKind, Watch};
use crate::Scene;
use rusty_components::{MaterialAsset, MaterialComponent, RenderMode};

fn paint(scene: &mut Scene, id: u32, color: [u8; 4]) {
    let mut mesh = scene.world.mesh_mut(id).unwrap();
    let painted: Vec<_> = mesh.vertices.iter().map(|v| v.with_color(color)).collect();
    mesh.vertices = painted.into();
    mesh.revision = rusty_components::MeshRevision::next();
}

fn ask(scene: &mut Scene, on: bool) {
    scene.materials.get_mut("stone").unwrap().vertex_colors = on;
}

#[test]
fn a_recoloured_vertex_reports_its_mesh_changed_and_its_alpha_alone_does_not() {
    let (mut scene, [floor, ..]) = baked();
    ask(&mut scene, true);
    paint(&mut scene, floor, [255, 255, 255, 0]);
    assert_eq!(whats(&scene), []);
    paint(&mut scene, floor, [255, 0, 0, 255]);
    assert_eq!(whats(&scene), [row(ChangeKind::Mesh, "Floor", "changed")]);
}

#[test]
fn colours_no_material_asks_for_are_no_input_until_one_does() {
    for mode in RenderMode::ALL {
        let (mut scene, [floor, ..]) = baked();
        scene.materials.get_mut("stone").unwrap().render_mode = mode;
        bake(&mut scene);
        paint(&mut scene, floor, [255, 0, 0, 9]);
        assert_eq!(whats(&scene), [], "{mode:?}");
        ask(&mut scene, true);
        let changed = [row(ChangeKind::Mesh, "Floor", "changed")];
        assert_eq!(whats(&scene), changed, "{mode:?}");
        bake(&mut scene);
        assert_eq!(whats(&scene), [], "{mode:?}");
        ask(&mut scene, false);
        assert_eq!(whats(&scene), changed, "{mode:?}");
    }
}

#[test]
fn the_run_that_shows_a_meshs_colours_is_part_of_its_print() {
    let (mut scene, [floor, ..]) = baked();
    let plain = MaterialAsset::default();
    scene.materials.insert("other".into(), plain);
    let mut worn = MaterialComponent::new("stone");
    worn.materials.push("other".into());
    scene.world.set_material(floor, Some(worn));
    let mut mesh = scene.world.mesh_mut(floor).unwrap();
    mesh.ranges = vec![0..6, 6..mesh.indices.len() as u32];
    drop(mesh);
    paint(&mut scene, floor, [255, 0, 0, 255]);
    ask(&mut scene, true);
    bake(&mut scene);
    assert_eq!(whats(&scene), []);
    ask(&mut scene, false);
    scene.materials.get_mut("other").unwrap().vertex_colors = true;
    assert_eq!(whats(&scene), [row(ChangeKind::Mesh, "Floor", "changed")]);
}

/// Stored in scene files, so these are what a bake of an earlier build recorded.
#[test]
fn a_mesh_without_colours_keeps_the_print_its_bake_stored() {
    let stored = [
        0x6232_76f3_973d_5a56,
        0x37e2_4c67_f3d3_980e,
        0x3047_b4ec_46d2_ac3c,
    ];
    for (mode, stored) in RenderMode::ALL.into_iter().zip(stored) {
        let (mut scene, [floor, ..]) = baked();
        scene.materials.get_mut("stone").unwrap().render_mode = mode;
        for asks in [false, true] {
            ask(&mut scene, asks);
            bake(&mut scene);
            let print = scene.lightmaps.inputs.meshes[&floor].shape;
            assert_eq!(print, stored, "{mode:?}, asks {asks}: {print:#x}");
        }
    }
}

/// A mesh's vertices are hashed once a revision, so one written without a new revision goes
/// unseen: a material's edit, each frame of a slider's drag, reads the kept hash.
#[test]
fn a_material_edit_reads_no_vertex_again() {
    for mode in [RenderMode::Transparent, RenderMode::Cutout] {
        let (mut scene, [floor, ..]) = baked();
        scene.materials.get_mut("stone").unwrap().render_mode = mode;
        ask(&mut scene, true);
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
