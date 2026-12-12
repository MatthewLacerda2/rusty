use std::collections::BTreeSet;

use crate::skeleton::rig::armature_owner;
use crate::Scene;
use rusty_components::MeshComponent;
use rusty_ecs::world::walks;
use rusty_ecs::World;

fn plain(scene: &mut Scene, n: usize) {
    for _ in 0..n {
        let id = scene.add_entity("Prop".to_string());
        let mesh = MeshComponent::new("Asset", Vec::new(), Vec::new());
        scene.world.set_mesh(id, Some(mesh));
    }
}

fn rig(scene: &mut Scene) -> u32 {
    let owner = armature_owner(scene);
    scene.sync_skeleton(owner);
    owner
}

fn walked(scene: &Scene) -> BTreeSet<u32> {
    scene.skinned_ids().into_iter().collect()
}

fn listed(scene: &Scene) -> BTreeSet<u32> {
    let owners = scene.skinned_ids().into_iter();
    owners.flat_map(|o| scene.listed_bones(o)).collect()
}

fn agrees(scene: &mut Scene) {
    let (owners, bones) = (walked(scene), listed(scene));
    assert_eq!(
        *scene.skinned_owners(),
        owners,
        "the kept owners are the walk's"
    );
    assert_eq!(
        *scene.listed_bone_ids(),
        bones,
        "the kept bones are the walk's"
    );
}

#[test]
fn a_quiet_tick_among_thousands_of_meshes_walks_no_column() {
    let mut scene = Scene::new();
    plain(&mut scene, 2000);
    let owner = rig(&mut scene);
    plain(&mut scene, 2000);
    agrees(&mut scene);
    assert_eq!(scene.skinned.walks, 1);
    let before = walks::of::<MeshComponent>();
    for _ in 0..10 {
        scene.build_skin_palettes();
        assert_eq!(*scene.skinned_owners(), BTreeSet::from([owner]));
    }
    assert_eq!(walks::of::<MeshComponent>(), before, "no Mesh column walk");
    assert_eq!(scene.skinned.walks, 1, "no rebuild on a quiet tick");
}

#[test]
fn a_skinned_mesh_enters_and_leaves_as_it_is_added_changed_and_destroyed() {
    let mut scene = Scene::new();
    plain(&mut scene, 50);
    assert!(scene.skinned_owners().is_empty());
    assert!(scene.listed_bone_ids().is_empty());
    let first = rig(&mut scene);
    agrees(&mut scene);
    let second = rig(&mut scene);
    agrees(&mut scene);
    assert_eq!(*scene.skinned_owners(), BTreeSet::from([first, second]));
    scene
        .world
        .mesh_mut(second)
        .unwrap()
        .skeleton
        .bones
        .truncate(1);
    agrees(&mut scene);
    scene.destroy_entity(first);
    agrees(&mut scene);
    assert_eq!(*scene.skinned_owners(), BTreeSet::from([second]));
    scene.world.set_mesh(second, None);
    agrees(&mut scene);
    assert!(scene.listed_bone_ids().is_empty());
    assert_eq!(scene.skinned.walks, 1, "every step followed the cursor");
}

#[test]
fn a_cleared_or_replaced_world_is_walked_again() {
    let mut scene = Scene::new();
    rig(&mut scene);
    agrees(&mut scene);
    scene.world.clear();
    assert!(scene.skinned_owners().is_empty(), "a clear rewinds the log");
    let again = rig(&mut scene);
    assert_eq!(*scene.skinned_owners(), BTreeSet::from([again]));
    let mut loaded = Scene::new();
    plain(&mut loaded, 3);
    let other = rig(&mut loaded);
    scene.world = std::mem::take(&mut loaded.world);
    agrees(&mut scene);
    assert_eq!(*scene.skinned_owners(), BTreeSet::from([other]));
    scene.world = World::new();
    assert!(scene.skinned_owners().is_empty(), "a fresh World is walked");
}
