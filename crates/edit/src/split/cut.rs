//! The cut itself, over a loaded scene and its document: which file each entity goes to.

use std::collections::{BTreeMap, BTreeSet};

use glam::{IVec3, Vec3};
use rusty_components::EntityRefs;
use rusty_scene::{Entity, Scene};

/// One file's entities, in document order, and a piece's world box.
pub(super) struct Part {
    pub entities: Vec<Entity>,
    pub bounds: Option<(Vec3, Vec3)>,
}

pub(super) struct Cut {
    pub base: Part,
    pub pieces: BTreeMap<[i32; 3], Part>,
    pub dropped: Vec<String>,
}

/// A file's entities and their world box; `None` keys the base.
type Home = (BTreeSet<u32>, Option<(Vec3, Vec3)>);

/// Bounded entities go to the cell of their bounds' centre, the rest to the base.
pub(super) fn cut(scene: &Scene, document: &[Entity], cell: Vec3) -> Cut {
    let mut homes: BTreeMap<Option<[i32; 3]>, Home> = BTreeMap::new();
    homes.entry(None).or_default();
    for entity in document {
        let bounds = world_bounds(scene, entity.id);
        let home = bounds.map(|(lo, hi)| index((lo + hi) * 0.5, cell));
        let (ids, union) = homes.entry(home).or_default();
        ids.insert(entity.id);
        if let Some((lo, hi)) = bounds {
            *union = Some(union.map_or((lo, hi), |(a, b)| (a.min(lo), b.max(hi))));
        }
    }
    let by_id: BTreeMap<u32, &Entity> = document.iter().map(|e| (e.id, e)).collect();
    let mut dropped = Vec::new();
    let mut part = |ids: &BTreeSet<u32>, bounds| Part {
        entities: file(document, &by_id, ids, &mut dropped),
        bounds,
    };
    let (base_ids, _) = homes.remove(&None).unwrap_or_default();
    let base = part(&base_ids, None);
    let pieces = homes
        .into_iter()
        .filter_map(|(home, (ids, bounds))| Some((home?, part(&ids, bounds))))
        .collect();
    Cut {
        base,
        pieces,
        dropped,
    }
}

fn index(point: Vec3, cell: Vec3) -> [i32; 3] {
    // `as` saturates: a point past i32's range lands in the last cell, never wraps.
    let IVec3 { x, y, z } = (point / cell).floor().as_ivec3();
    [x, y, z]
}

/// Its own mesh's and collider's world boxes; a non-finite one counts as none.
fn world_bounds(scene: &Scene, id: u32) -> Option<(Vec3, Vec3)> {
    let world = &scene.world;
    let mesh = world
        .mesh(id)
        .and_then(|m| m.world_aabb(world.local_to_world(id)));
    let collider = world.collider_bounds(id);
    let union = match (mesh, collider) {
        (Some((a, b)), Some((c, d))) => Some((a.min(c), b.max(d))),
        (one, other) => one.or(other),
    };
    union.filter(|(lo, hi)| lo.is_finite() && hi.is_finite())
}

/// `ids` whole, their missing ancestors as pivots.
fn file(
    document: &[Entity],
    by_id: &BTreeMap<u32, &Entity>,
    ids: &BTreeSet<u32>,
    dropped: &mut Vec<String>,
) -> Vec<Entity> {
    let mut pivots = BTreeSet::new();
    for &id in ids {
        let mut up = by_id.get(&id).and_then(|e| e.parent_id);
        while let Some(parent) = up.filter(|p| !ids.contains(p) && pivots.insert(*p)) {
            up = by_id.get(&parent).and_then(|e| e.parent_id);
        }
    }
    let held = |id: u32| ids.contains(&id) || pivots.contains(&id);
    let mut out = Vec::new();
    for entity in document.iter().filter(|e| held(e.id)) {
        let mut kept = match ids.contains(&entity.id) {
            true => entity.clone(),
            false => pivot(entity),
        };
        kept.children.retain(|&c| held(c));
        kept.parent_id = kept.parent_id.filter(|&p| held(p));
        kept.each_ref(&mut |field, target| {
            if !held(target) {
                let to = by_id.get(&target).map_or("", |e| e.name.as_str());
                dropped.push(format!(
                    "'{}' ({}) {field} names '{to}' ({target}) in another file",
                    entity.name, entity.id
                ));
            }
        });
        kept.remap_refs(&|id| held(id).then_some(id));
        out.push(kept);
    }
    out
}

/// No component, so the hierarchy reads the same.
fn pivot(entity: &Entity) -> Entity {
    let mut pivot = Entity::new(entity.id, entity.name.clone());
    pivot.active = entity.active;
    pivot.is_static = entity.is_static;
    pivot.layer = entity.layer;
    pivot.transform = entity.transform.clone();
    pivot.parent_id = entity.parent_id;
    pivot.parent_bone = entity.parent_bone.clone();
    pivot.children = entity.children.clone();
    pivot
}
