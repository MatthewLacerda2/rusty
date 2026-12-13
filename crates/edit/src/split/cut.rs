//! Which file each entity goes to.

use std::collections::{BTreeMap, BTreeSet};

use glam::{IVec3, Vec3};
use rusty_components::EntityRefs;
use rusty_scene::{Entity, Scene};

pub(super) struct Part {
    pub entities: Vec<Entity>,
    pub bounds: Option<(Vec3, Vec3)>,
}

pub(super) struct Cut {
    pub base: Part,
    pub pieces: BTreeMap<[i32; 3], Part>,
    pub dropped: Vec<String>,
}

type Home = (BTreeSet<u32>, Option<(Vec3, Vec3)>);

/// A group goes whole to the cell of its bounds' centre; one without, to the base.
pub(super) fn cut(scene: &Scene, document: &[Entity], cell: Vec3) -> Cut {
    let by_id: BTreeMap<u32, &Entity> = document.iter().map(|e| (e.id, e)).collect();
    let top = groups(document, &by_id);
    let bounds: BTreeMap<u32, (Vec3, Vec3)> = document
        .iter()
        .filter_map(|e| Some((e.id, world_bounds(scene, e.id)?)))
        .collect();
    let mut group_bounds: BTreeMap<u32, (Vec3, Vec3)> = BTreeMap::new();
    for (id, &(lo, hi)) in &bounds {
        let union = group_bounds.entry(top[id]).or_insert((lo, hi));
        *union = (union.0.min(lo), union.1.max(hi));
    }
    let mut homes: BTreeMap<Option<[i32; 3]>, Home> = BTreeMap::new();
    homes.entry(None).or_default();
    for entity in document {
        let group = group_bounds.get(&top[&entity.id]);
        let home = group.map(|&(lo, hi)| index((lo + hi) * 0.5, cell));
        let (ids, union) = homes.entry(home).or_default();
        ids.insert(entity.id);
        if let Some(&(lo, hi)) = bounds.get(&entity.id) {
            *union = Some(union.map_or((lo, hi), |(a, b)| (a.min(lo), b.max(hi))));
        }
    }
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

/// Each entity's group: an instance (a load rebuilds missing parts), an owner with all hung
/// from its bones, an `Animator` with its hierarchy.
fn groups(document: &[Entity], by_id: &BTreeMap<u32, &Entity>) -> BTreeMap<u32, u32> {
    let mut up: BTreeMap<u32, u32> = document.iter().map(|e| (e.id, e.id)).collect();
    let mut join = |a: u32, b: u32| {
        let (a, b) = (find(&mut up, a), find(&mut up, b));
        if a != b && up.contains_key(&b) {
            up.insert(a.max(b), a.min(b));
        }
    };
    for entity in document {
        let parent = entity.parent_id.and_then(|p| by_id.get(&p));
        if let (Some((linked, part)), Some(parent)) = (source(entity), parent) {
            if part != 0 && source(parent).is_some_and(|(s, _)| s == linked) {
                join(entity.id, parent.id);
            }
        }
        let mut at = Some(entity);
        while let Some(here) = at {
            let parent = here.parent_id;
            if let Some(owner) = parent.filter(|_| !here.parent_bone.is_empty()) {
                join(entity.id, owner);
            }
            if here.id != entity.id && here.animator.is_some() {
                join(entity.id, here.id);
            }
            at = parent.and_then(|p| by_id.get(&p).copied());
        }
    }
    let ids = document.iter().map(|e| e.id);
    ids.map(|id| (id, find(&mut up, id))).collect()
}

fn source(e: &Entity) -> Option<(&str, u32)> {
    e.prefab_link
        .as_ref()
        .map(|l| (l.source.as_str(), l.local_id))
}

/// Halves the path it walks, so a long chain of joins stays cheap.
fn find(up: &mut BTreeMap<u32, u32>, mut id: u32) -> u32 {
    while let Some(&next) = up.get(&id).filter(|&&n| n != id) {
        let skip = up.get(&next).copied().unwrap_or(next);
        up.insert(id, skip);
        id = skip;
    }
    id
}

fn index(point: Vec3, cell: Vec3) -> [i32; 3] {
    // `as` saturates, never wraps.
    let IVec3 { x, y, z } = (point / cell).floor().as_ivec3();
    [x, y, z]
}

/// Its mesh's and collider's world box; a non-finite one counts as none.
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
        // A pivot holds no component: a reference to one is cut.
        let whole = |id: u32| ids.contains(&id);
        kept.each_ref(&mut |field, target| {
            if !whole(target) {
                let to = by_id.get(&target).map_or("", |e| e.name.as_str());
                dropped.push(format!(
                    "'{}' ({}) {field} names '{to}' ({target}), whole only in another file",
                    entity.name, entity.id
                ));
            }
        });
        kept.remap_refs(&|id| whole(id).then_some(id));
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
