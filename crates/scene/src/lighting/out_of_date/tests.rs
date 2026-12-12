use std::collections::{BTreeMap, BTreeSet};

use super::{BakedInputs, Print, SceneInputs};
use crate::lighting::lightmap_set::LightmapSet;
use crate::runtime::renumber::Moves;

fn inputs(meshes: &[u32], lights: &[u32]) -> BakedInputs {
    let print = |id: u32| {
        (
            id,
            Print {
                pose: u64::from(id),
                shape: u64::MAX - u64::from(id),
            },
        )
    };
    BakedInputs {
        scene: Some(SceneInputs {
            settings: Default::default(),
            diffuse_model: Default::default(),
            mixed_lighting_mode: Default::default(),
            environment: 7,
        }),
        meshes: meshes.iter().map(|&id| print(id)).collect(),
        lights: lights.iter().map(|&id| print(id)).collect(),
    }
}

#[test]
fn inputs_save_as_rows_and_read_back_whole() {
    let mut set = LightmapSet::default();
    set.inputs = inputs(&[3, 9], &[4]);
    let text = serde_json::to_string(&set).unwrap();
    assert!(
        text.contains("\"meshes\":[[3,3,18446744073709551612],[9,"),
        "{text}"
    );
    let back: LightmapSet = serde_json::from_str(&text).unwrap();
    assert_eq!(back.inputs, set.inputs, "a u64 survives the file exactly");
    let none = serde_json::to_string(&LightmapSet::default()).unwrap();
    assert!(
        !none.contains("inputs"),
        "a set without a record writes none: {none}"
    );
}

#[test]
fn a_set_keeps_its_members_inputs_through_renumbering_and_splits() {
    let mut set = LightmapSet::default();
    set.inputs = inputs(&[1, 2], &[5]);
    let moves = Moves::to_file(&BTreeMap::from([(2, 20), (5, 50)]), 51);
    let moved = set.remap(&moves).unwrap();
    assert_eq!(
        moved.inputs.meshes.keys().copied().collect::<Vec<_>>(),
        [1, 20]
    );
    assert!(moved.inputs.lights.contains_key(&50));
    let colliding = Moves::to_file(&BTreeMap::from([(2, 1)]), 3);
    let onto = set.remap(&colliding).unwrap().inputs.meshes;
    assert_eq!(
        onto.get(&1).map(|p| p.pose),
        Some(2),
        "the moved, live one wins"
    );
    let mut kept = set.clone();
    kept.keep_only(&BTreeSet::from([1]));
    assert_eq!(kept.inputs.meshes.len(), 1);
    assert!(kept.inputs.lights.is_empty() && kept.inputs.scene.is_some());
    let file = set.for_document(&BTreeSet::from([2]), None);
    assert_eq!(
        file.inputs, set.inputs,
        "one scene: a deleted entity's row is saved"
    );
    set.forget(&BTreeSet::from([1, 5]));
    assert_eq!(set.inputs.meshes.keys().copied().collect::<Vec<_>>(), [2]);
    set.clear();
    assert!(set.inputs.is_empty(), "cleared lightmaps record no bake");
}

#[test]
fn a_join_adds_the_incoming_scene_s_prints_and_each_scene_keeps_its_settings() {
    let mut world = LightmapSet::default();
    world.inputs = inputs(&[1], &[]);
    let mut incoming = LightmapSet::default();
    incoming.inputs = inputs(&[10], &[11]);
    incoming.inputs.scene.as_mut().unwrap().environment = 99;
    world.join(0, incoming, 4);
    assert_eq!(world.inputs.meshes.len(), 2);
    let env = |set: &LightmapSet, h| set.baked_scene(Some(h)).map(|s| s.environment);
    assert_eq!((env(&world, 0), env(&world, 4)), (Some(7), Some(99)));
    let own = |h, ids: &'static [u32]| world.part(h, |id| ids.contains(&id)).inputs;
    assert_eq!(own(4, &[10, 11]).scene.map(|s| s.environment), Some(99));
    assert_eq!(own(0, &[1]), inputs(&[1], &[]), "each file saves its own");
    world.leave(4, &BTreeSet::from([10, 11]));
    assert_eq!(
        world.inputs,
        inputs(&[1], &[]),
        "an unload takes them back out"
    );
}

#[test]
fn an_unbaked_scene_stays_unbaked_after_a_baked_one_comes_and_goes() {
    let mut world = LightmapSet::default();
    let mut incoming = LightmapSet::default();
    incoming.inputs = inputs(&[10], &[]);
    world.join(0, incoming, 4);
    assert!(world.has_record() && world.baked_scene(Some(0)).is_none());
    assert!(world.part(0, |id| id == 1).inputs.is_empty());
    world.leave(4, &BTreeSet::from([10]));
    assert!(!world.has_record() && world.inputs.is_empty());
}
