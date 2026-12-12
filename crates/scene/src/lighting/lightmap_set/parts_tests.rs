use std::collections::BTreeSet;

use super::super::{LightmapEntry, LightmapSet};

fn entry(entity: u32, page: u32) -> LightmapEntry {
    LightmapEntry {
        entity,
        page,
        scale_offset: [1.0, 1.0, 0.0, 0.0],
    }
}

fn scene(name: &str, pages: usize, masked: bool, ids: &[u32]) -> LightmapSet {
    let list = |kind: &str| (0..pages).map(|k| format!("{name}_{kind}{k}")).collect();
    let mut set = LightmapSet {
        pages: list("page"),
        masks: if masked { list("mask") } else { Vec::new() },
        ..LightmapSet::default()
    };
    for (k, &id) in ids.iter().enumerate() {
        set.insert(entry(id, (k % pages.max(1)) as u32));
        set.channels.insert(id, 0);
    }
    set
}

#[test]
fn a_set_never_joined_is_one_part_of_everything() {
    let set = scene("a", 2, true, &[1, 2]);
    assert_eq!(set.parts().len(), 1);
    let lists = set.part_lists();
    assert_eq!(lists, [[&set.pages[..], &[] as &[String], &set.masks[..]]]);
    assert_eq!(set.part(0, |_| true), set, "whole");
}

#[test]
fn a_join_appends_the_pages_and_moves_the_entries_past_them() {
    let mut world = scene("a", 2, true, &[1, 2]);
    world.join(0, scene("b", 1, false, &[10]), 3);
    assert_eq!(world.pages, ["a_page0", "a_page1", "b_page0"]);
    assert_eq!(world.get(10).map(|e| e.page), Some(2), "past a's two pages");
    assert_eq!(world.get(2).map(|e| e.page), Some(1), "a's stay");
    assert_eq!(world.mask_channel(10), Some(0));
    let lists = world.part_lists();
    assert_eq!(lists[1][0], ["b_page0"]);
    assert!(lists[1][2].is_empty(), "b has no shadowmask");
    assert_eq!(lists[0][2].len(), 2);
    assert_eq!(world.part_of_page(2), Some(3));
    assert_eq!(world.part_of_page(1), Some(0));
    assert_eq!(world.part_of_page(3), None);
}

#[test]
fn a_part_is_its_scene_file_s_set_again() {
    let (a, b) = (scene("a", 2, true, &[1, 2]), scene("b", 1, true, &[10]));
    let mut world = a.clone();
    world.join(0, b.clone(), 3);
    assert_eq!(world.part(3, |id| id == 10), b);
    assert_eq!(world.part(0, |id| id < 10), a);
    assert!(world.part(7, |_| false).pages.is_empty(), "no such scene");
}

#[test]
fn a_leave_takes_its_pages_out_and_moves_the_later_entries_down() {
    let mut world = scene("a", 1, false, &[1]);
    world.join(0, scene("b", 2, false, &[10, 11]), 3);
    world.join(0, scene("c", 1, false, &[20]), 4);
    assert_eq!(world.get(20).map(|e| e.page), Some(3));
    world.leave(3, &BTreeSet::from([10, 11]));
    assert_eq!(world.pages, ["a_page0", "c_page0"]);
    assert_eq!(world.get(20).map(|e| e.page), Some(1), "moved down past b");
    assert!(world.get(10).is_none() && world.mask_channel(11).is_none());
    assert_eq!(world.parts().len(), 2);
    world.leave(4, &BTreeSet::from([20]));
    assert_eq!(world.parts().len(), 1, "one scene again");
    assert_eq!(world, scene("a", 1, false, &[1]));
}

#[test]
fn joined_rebuilds_the_world_s_set_from_each_scene_s() {
    let (a, b) = (scene("a", 1, true, &[1]), scene("b", 2, true, &[10, 11]));
    let mut by_join = a.clone();
    by_join.join(0, b.clone(), 5);
    assert_eq!(LightmapSet::joined(vec![(0, a.clone()), (5, b)]), by_join);
    assert_eq!(
        LightmapSet::joined(vec![(0, a.clone())]),
        a,
        "one scene: as it was"
    );
}

#[test]
fn an_empty_scene_joins_with_its_channels_and_no_page() {
    let mut world = scene("a", 1, false, &[1]);
    let mut lit = LightmapSet::default();
    lit.channels.insert(30, 2);
    world.join(0, lit, 2);
    assert_eq!(world.mask_channel(30), Some(2));
    assert_eq!(world.part_lists()[1], [&[] as &[String]; 3]);
    world.leave(2, &BTreeSet::from([30]));
    assert!(world.mask_channel(30).is_none());
}

#[test]
fn a_document_saves_the_parts_its_entities_are_on() {
    let (a, b) = (scene("a", 1, false, &[1]), scene("b", 1, false, &[10]));
    let mut world = a.clone();
    world.join(0, b.clone(), 3);
    assert_eq!(world.for_document(&BTreeSet::from([10]), None), b);
    assert_eq!(world.for_document(&BTreeSet::from([1]), None), a);
    assert!(world.for_document(&BTreeSet::new(), None).pages.is_empty());
    let both = world.for_document(&BTreeSet::from([1, 10]), None);
    assert_eq!(both.pages, world.pages, "both scenes in one file");
    assert_eq!(
        a.for_document(&BTreeSet::from([1]), None),
        a,
        "never joined: as it was"
    );
}
