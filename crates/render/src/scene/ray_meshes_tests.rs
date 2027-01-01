use super::*;
use rusty_components::mesh::MeshData;

fn named(handles: &mut MeshHandles, spec: &str) -> (RayMeshes, MeshHandle) {
    let mesh = handles.intern(&mesh_id(spec));
    let kept = Kept {
        users: 1,
        ..Kept::default()
    };
    let kept = [(mesh, kept)].into();
    let shapes = RayMeshes {
        kept,
        ..Default::default()
    };
    (shapes, mesh)
}

#[test]
fn a_shape_is_read_once_until_its_source_changes() {
    let mut handles = MeshHandles::default();
    let mut library = MeshLibrary::new();
    let (mut shapes, mesh) = named(&mut handles, "blob");
    let data = |size: f32| MeshData {
        positions: vec![[0.0; 3], [size, 0.0, 0.0], [0.0, size, 0.0]],
        indices: vec![0, 1, 2],
        ..Default::default()
    };
    assert!(!shapes.refresh(&library, &handles), "no such mesh");
    assert!(shapes.shape(mesh).is_none());
    library.insert("blob".into(), data(1.0).into());
    assert!(shapes.refresh(&library, &handles));
    assert!(!shapes.refresh(&library, &handles), "read once");
    assert_eq!(shapes.shape(mesh).unwrap().tree().tris.len(), 1);
    library.insert("blob".into(), data(2.0).into());
    assert!(shapes.refresh(&library, &handles), "replaced");
    library.remove("blob");
    assert!(shapes.refresh(&library, &handles), "deleted");
    assert!(shapes.shape(mesh).is_none());
}

#[test]
fn a_model_is_read_again_once_its_file_appears_or_is_written() {
    let mut handles = MeshHandles::default();
    let library = MeshLibrary::new();
    let file =
        rusty_test_support::temp::dir().join(format!("ray_shape_{}.obj", std::process::id()));
    let file = file.to_string_lossy().into_owned();
    let (mut shapes, mesh) = named(&mut handles, &format!("{file}::0"));
    assert!(!shapes.refresh(&library, &handles), "missing");
    let source = |shapes: &RayMeshes| shapes.kept[&mesh].source;
    let missing = Source::File { existed: false };
    shapes.retry(&handles);
    assert_eq!(source(&shapes), missing, "still missing");
    std::fs::write(&file, "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n").unwrap();
    shapes.retry(&handles);
    assert_eq!(source(&shapes), Source::Unread, "it appeared");
    shapes.refresh(&library, &handles);
    assert_eq!(source(&shapes), Source::File { existed: true });
    shapes.retry(&handles);
    assert_eq!(source(&shapes), Source::File { existed: true }, "no timer");
    shapes.forget(&Stale::new(vec!["other.obj".into()]), &handles);
    assert_eq!(source(&shapes), Source::File { existed: true });
    shapes.forget(&Stale::new(vec![file.clone()]), &handles);
    assert_eq!(source(&shapes), Source::Unread, "it was written");
    let _ = std::fs::remove_file(&file);
}

#[test]
fn a_colour_keeps_a_dark_leaf_s_shade_in_its_face_word() {
    let mesh = MeshHandle(0);
    let color = [0.02, 0.08, 1.0];
    let word = RayMesh { mesh, color }.face();
    assert_eq!(word & 7, face::FRONT | face::STANDS_IN);
    let bytes = [0, 8, 16].map(|at| (word >> face::COLOR_SHIFT >> at) & 0xff);
    for (byte, want) in bytes.into_iter().zip(color) {
        let read = (byte as f32 / 255.0).powi(2);
        assert!((read - want).abs() < 0.02 * want, "{read}, not {want}");
    }
}
