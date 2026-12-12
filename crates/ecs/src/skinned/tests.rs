use std::collections::BTreeSet;

use crate::world::walks;
use crate::World;
use rusty_components::MeshComponent;

fn plain(w: &mut World, n: usize) {
    for i in 0..n {
        let id = w.spawn(format!("prop{i}"));
        w.set_mesh(
            id,
            Some(MeshComponent::new("Asset", Vec::new(), Vec::new())),
        );
    }
}

/// An owner and its listed bones, the bones children of the owner.
fn rig(w: &mut World, bones: usize) -> (u32, Vec<u32>) {
    let owner = w.spawn("Rig".to_string());
    let ids: Vec<u32> = (0..bones).map(|i| w.spawn(format!("bone{i}"))).collect();
    let mut mesh = MeshComponent::new("Rig", Vec::new(), Vec::new());
    mesh.skeleton.bones = ids.iter().copied().map(Some).collect();
    w.set_mesh(owner, Some(mesh));
    (owner, ids)
}

/// What the index keeps, worked out by walking the whole Mesh column.
fn walked(w: &World) -> (BTreeSet<u32>, BTreeSet<u32>) {
    let owners = w.ids_with_mesh_where(|m| !m.skeleton.bones.is_empty());
    let slots = owners
        .iter()
        .flat_map(|&o| w.mesh(o).unwrap().skeleton.bones.clone());
    let bones = slots.flatten().collect();
    (owners.into_iter().collect(), bones)
}

fn agrees(w: &mut World) {
    let (owners, bones) = walked(w);
    assert_eq!(
        *w.skinned_owners(),
        owners,
        "the kept owners are the walk's"
    );
    assert_eq!(*w.skeleton_bones(), bones, "the kept bones are the walk's");
}

#[test]
fn a_quiet_tick_among_thousands_of_meshes_walks_no_column() {
    let mut w = World::new();
    plain(&mut w, 2000);
    let (owner, bones) = rig(&mut w, 3);
    plain(&mut w, 2000);
    agrees(&mut w);
    let before = walks::of::<MeshComponent>();
    for _ in 0..10 {
        assert_eq!(*w.skinned_owners(), BTreeSet::from([owner]));
        assert_eq!(w.skeleton_bones().len(), bones.len());
    }
    assert_eq!(walks::of::<MeshComponent>(), before, "no Mesh column walk");
    assert_eq!(w.skinned_walks(), 1, "no rebuild on a quiet tick");
}

#[test]
fn a_skinned_mesh_enters_and_leaves_as_it_is_added_changed_and_destroyed() {
    let mut w = World::new();
    plain(&mut w, 50);
    assert!(w.skinned_owners().is_empty());
    assert!(w.skeleton_bones().is_empty());
    let (first, _) = rig(&mut w, 3);
    agrees(&mut w);
    let (second, _) = rig(&mut w, 4);
    agrees(&mut w);
    assert_eq!(*w.skinned_owners(), BTreeSet::from([first, second]));
    w.mesh_mut(second).unwrap().skeleton.bones.truncate(1);
    agrees(&mut w);
    let plain_id = w.ids()[0];
    let skinned = w.mesh(first).unwrap().clone();
    w.set_mesh(plain_id, Some(skinned));
    agrees(&mut w);
    w.despawn(first);
    w.set_mesh(plain_id, None);
    agrees(&mut w);
    assert_eq!(*w.skinned_owners(), BTreeSet::from([second]));
    w.mesh_mut(second).unwrap().skeleton.bones.clear();
    agrees(&mut w);
    assert!(w.skeleton_bones().is_empty());
    assert_eq!(w.skinned_walks(), 1, "every step followed the cursor");
}

#[test]
fn a_cleared_or_rewound_world_is_walked_again() {
    let mut w = World::new();
    rig(&mut w, 2);
    agrees(&mut w);
    w.clear();
    assert!(w.skinned_owners().is_empty(), "a clear rewinds the log");
    let (again, _) = rig(&mut w, 2);
    assert_eq!(*w.skinned_owners(), BTreeSet::from([again]));
    w.rewind_changes();
    rig(&mut w, 1);
    agrees(&mut w);
    assert_eq!(w.skinned_walks(), 3);
}
