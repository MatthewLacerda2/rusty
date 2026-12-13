use std::collections::BTreeSet;

use super::inventory::fields;
use super::marks::{all, base, Mark};
use super::Keyed;
use crate::Despawn;

fn keyed() -> Vec<&'static Mark> {
    let keyed: Vec<_> = fields()
        .into_iter()
        .filter(|f| f.keyed == Keyed::Dropped)
        .collect();
    let marks = all().into_iter().filter(|m| m.part.is_none());
    let found: Vec<_> = marks
        .filter(|m| keyed.iter().any(|f| f.name == m.field()))
        .collect();
    assert_eq!(found.len(), keyed.len(), "every keyed field has a mark");
    found
}

#[test]
fn the_despawn_door_drops_every_keyed_entry() {
    for mark in keyed() {
        let (mut scene, base) = base();
        (mark.set)(&mut scene, base);
        assert!((mark.is_set)(&scene, base), "{} set", mark.name);
        scene.despawn_batch(&BTreeSet::from([base]), Despawn::EditMode);
        assert!(!(mark.is_set)(&scene, base), "{} dropped", mark.name);
    }
}
