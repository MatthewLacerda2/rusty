use glam::{Quat, Vec3};

use super::*;

fn node(name: &str, parent: Option<usize>) -> ModelNode {
    ModelNode {
        name: name.to_string(),
        parent,
        bone: None,
        translation: Vec3::ZERO,
        rotation: Quat::IDENTITY,
        scale: Vec3::ONE,
        mesh: Some(name.to_string()),
    }
}

fn flat(names: &[&str]) -> Breaks {
    let nodes: Vec<_> = names.iter().map(|n| node(n, None)).collect();
    break_sets(&nodes)
}

#[test]
fn a_piece_name_reads_as_a_level_name_does() {
    assert_eq!(node_break("Vase_BREAK0"), Some(("Vase", 0, "")));
    assert_eq!(
        node_break("big_vase_break12.001"),
        Some(("big_vase", 12, ".001"))
    );
    for plain in ["Vase", "Vase_BREAK", "Vase_BREAKx", "_BREAK1", "VaseBREAK1"] {
        assert_eq!(node_break(plain), None, "{plain}");
    }
}

#[test]
fn pieces_join_the_whole_beside_them_in_file_order() {
    let found = flat(&[
        "Vase_BREAK1",
        "Vase",
        "Lid",
        "Vase_BREAK0",
        "Vase.001",
        "Vase_BREAK0.001",
    ]);
    assert!(found.warnings.is_empty(), "{:?}", found.warnings);
    let sets: Vec<_> = found
        .sets
        .iter()
        .map(|s| (s.name.as_str(), s.whole.clone(), s.pieces.clone()))
        .collect();
    assert_eq!(
        sets,
        [
            ("Vase", vec![1], vec![0, 3]),
            ("Vase.001", vec![4], vec![5])
        ]
    );
}

#[test]
fn a_whole_may_be_lod_levels_or_the_pieces_parent() {
    let levels = flat(&["Vase_LOD1", "Vase_LOD0", "Vase_BREAK0"]);
    assert_eq!(levels.sets[0].whole, [0, 1]);
    assert!(levels.sets[0].lod && levels.warnings.is_empty());
    let under = [
        node("Vase_LOD0", None),
        node("Vase_LOD1", None),
        node("Vase_BREAK0", Some(0)),
        node("Vase_BREAK1", None),
    ];
    let one_set = break_sets(&under);
    assert_eq!(one_set.sets.len(), 1, "a child of a level and a sibling");
    assert_eq!(one_set.sets[0].pieces, [2, 3]);
    let nodes = [node("Vase", None), node("Vase_BREAK0", Some(0))];
    let parented = break_sets(&nodes);
    assert_eq!(parented.sets[0].whole, [0]);
    assert_eq!(parented.sets[0].pieces, [1]);
}

#[test]
fn pieces_with_no_whole_warn_once_naming_it() {
    let found = flat(&["Vase_BREAK0", "Vase_BREAK1", "Crate"]);
    assert!(found.sets.is_empty());
    assert_eq!(found.warnings.len(), 1, "{:?}", found.warnings);
    let said = &found.warnings[0];
    assert!(said.contains("`Vase`"), "{said}");
    assert!(said.contains("Vase_BREAK0, Vase_BREAK1"), "{said}");
}

#[test]
fn a_name_with_a_level_and_a_piece_is_said_once_and_is_neither() {
    let found = flat(&["Vase", "Vase_LOD1_BREAK0", "Vase_BREAK0_LOD1"]);
    assert!(found.sets.is_empty());
    assert_eq!(found.warnings.len(), 1, "{:?}", found.warnings);
    assert!(found.warnings[0].contains("Vase_LOD1_BREAK0, Vase_BREAK0_LOD1"));
    assert_eq!(node_lod("Vase_BREAK0_LOD1"), None);
    assert_eq!(node_break("Vase_LOD1_BREAK0"), None);
}

#[test]
fn volume_is_the_enclosed_space_wherever_the_mesh_sits() {
    let corners = [[0, 0, 0], [2, 0, 0], [0, 3, 0], [0, 0, 4]];
    let faces = [0, 2, 1, 0, 1, 3, 0, 3, 2, 1, 2, 3];
    let vertices: Vec<_> = corners
        .iter()
        .map(|c| {
            let at = glam::Vec3::from(c.map(|v| v as f32 + 100.0));
            crate::Vertex::new(at, Vec3::Y, [0.0; 2])
        })
        .collect();
    let sub = crate::SubMesh {
        id: "Tet".into(),
        vertices: vertices.into(),
        indices: faces.to_vec().into(),
        ranges: Vec::new(),
        skin: None,
        clips: Vec::new(),
        node_name: None,
        clusters: None,
        lods: None,
    };
    assert!((volume(&sub) - 4.0).abs() < 1e-4, "{}", volume(&sub));
}
