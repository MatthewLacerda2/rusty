//! The retained documents always equal a full read, over random edits, and a read costs the ids
//! that changed.

use proptest::prelude::*;

use super::{Refreshed, SavedDocuments};
use crate::changes::ops::{apply, Op};
use crate::World;
use rusty_components::{CameraComponent, ScriptComponent};

#[derive(Clone, Debug)]
enum Step {
    Base(Op),
    Camera(usize, bool),
    Script(usize),
    Rename(usize),
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        6 => crate::edit_ops!().prop_map(Step::Base),
        1 => (0usize..10, any::<bool>()).prop_map(|(i, on)| Step::Camera(i, on)),
        1 => (0usize..10).prop_map(Step::Script),
        1 => (0usize..10).prop_map(Step::Rename),
    ]
}

fn run(w: &mut World, step: &Step) {
    let pick = |w: &World, i: usize| w.ids().get(i).copied();
    match step {
        Step::Base(op) => apply(w, op),
        Step::Camera(i, on) => {
            if let Some(id) = pick(w, *i) {
                w.set_camera(id, on.then(CameraComponent::default));
            }
        }
        Step::Script(i) => {
            if let Some(mut scripts) = pick(w, *i).and_then(|id| w.scripts_mut(id)) {
                scripts.push(ScriptComponent {
                    path: "s.lua".into(),
                    ..Default::default()
                });
            }
        }
        Step::Rename(i) => {
            if let Some(id) = pick(w, *i) {
                w.set_name(id, format!("renamed {id}"));
            }
        }
    }
}

fn agree(w: &World, kept: &mut SavedDocuments) -> Result<(), TestCaseError> {
    kept.refresh(w);
    let retained = SavedDocuments::in_order(&kept.documents(), w.ids());
    // `Entity` has no `PartialEq`: its debug form shows every field.
    prop_assert_eq!(
        format!("{retained:?}"),
        format!("{:?}", w.collect_documents())
    );
    Ok(())
}

proptest! {
    #[test]
    fn retained_documents_equal_a_full_read(steps in proptest::collection::vec(step(), 1..60)) {
        let mut w = World::new();
        let mut kept = SavedDocuments::open(&w);
        for step in &steps {
            run(&mut w, step);
            if matches!(step, Step::Base(Op::Read)) {
                agree(&w, &mut kept)?;
            }
        }
        agree(&w, &mut kept)?;
    }
}

#[test]
fn a_refresh_reads_only_the_ids_written_since_the_last() {
    let mut w = World::new();
    let ids: Vec<u32> = (0..1000).map(|i| w.spawn(format!("e{i}"))).collect();
    let mut kept = SavedDocuments::open(&w);
    assert_eq!(kept.refresh(&w), Refreshed::Ids(0));
    w.transform_mut(ids[3]).expect("live").position.x = 2.0;
    w.set_name(ids[7], "moved".into());
    assert_eq!(kept.refresh(&w), Refreshed::Ids(2));
    let docs = kept.documents();
    assert_eq!(docs[&ids[3]].transform.position.x, 2.0);
    assert_eq!(docs[&ids[7]].name, "moved");
    w.despawn(ids[9]);
    assert!(matches!(kept.refresh(&w), Refreshed::Ids(_)));
    assert!(!kept.documents().contains_key(&ids[9]));
    w.clear();
    assert_eq!(kept.refresh(&w), Refreshed::All);
    assert!(kept.documents().is_empty());
}

#[test]
fn a_refresh_while_a_reader_holds_the_last_documents_leaves_them_as_they_were() {
    let mut w = World::new();
    let id = w.spawn("e".into());
    let mut kept = SavedDocuments::open(&w);
    let held = kept.documents();
    w.set_name(id, "after".into());
    kept.refresh(&w);
    assert_eq!(held[&id].name, "e");
    assert_eq!(kept.documents()[&id].name, "after");
}
