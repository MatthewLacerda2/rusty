//! A cell's patches link to each other, one a surface, and never in a ring.

use super::unseen::RISE;
use super::*;
use crate::postfx::effects::surface_cache::{KEEP, TILE};

/// Frames after which each tile asks at the same pixel again, past a patch's keep.
const TURN: u32 = (KEEP / (TILE * TILE) + 1) * TILE * TILE;

/// The slots of a patch's cell and side from it on, as every reader walks them.
fn chain(all: &[Patch], from: usize) -> Vec<usize> {
    let mut met = vec![from];
    let mut next = all[from].next;
    while next != 0 && met.len() <= all.len() {
        let at = next as usize - 1;
        if (all[at].cell, all[at].side) != (all[from].cell, all[from].side) {
            break;
        }
        assert!(!met.contains(&at), "slot {from}: {met:?} leads to {at}");
        met.push(at);
        next = all[at].next;
    }
    met
}

/// Its free slots are given in the order they first were: each cell gets its own again.
#[test]
fn gpu_a_cell_given_its_own_old_slot_links_to_no_patch_twice() {
    let Some(mut r) = renderer() else {
        return;
    };
    // Out of view, or covered by a floor that rose within the same cells.
    for covered in [false, true] {
        let mut scene = floor();
        let floor = scene.find_entity_by_name("floor").unwrap();
        let raise = |scene: &mut Scene, by: f32| {
            scene.world.transform_mut(floor).unwrap().position.y += by;
        };
        let mut view = ssil::view(&r);
        let made = |all: &[Patch], frame| -> Vec<usize> {
            let slots = (0..all.len()).filter(|&i| all[i].seen == frame);
            slots.filter(|&i| all[i].faces(Vec3::Y)).collect()
        };
        let mut old = Vec::new();
        let mut back = Vec::new();
        let mut all = Vec::new();
        one_bounce(|| {
            frames(&mut r, &mut view, &scene, &above(), 1);
            old = made(&slots(&r, &view), 1);
            if covered {
                raise(&mut scene, RISE);
                frames(&mut r, &mut view, &scene, &above(), TURN - 1);
                raise(&mut scene, -RISE);
            } else {
                frames(&mut r, &mut view, &scene, &away(), TURN - 1);
            }
            frames(&mut r, &mut view, &scene, &above(), 1);
            all = slots(&r, &view);
            back = made(&all, TURN + 1);
        });
        let own = back.iter().filter(|i| old.contains(i)).count();
        assert!(own > 20, "covered {covered}: {own} of {}", old.len());
        let two = (back.iter())
            .filter(|&&i| chain(&all, i).len() == 2)
            .count();
        eprintln!("[surface cache] covered {covered}: {own} slots again, {two} chains of two");
        assert_eq!(two > 20, covered, "{two} still hold the floor over them");
    }
}
