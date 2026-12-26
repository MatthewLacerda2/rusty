//! What a pick reads of each LOD Group, kept until the group changes.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::Arc;

use glam::Vec3;

use super::{drawn, max_scale, Lens, FADE_IN};
use crate::gpu::ops::{remade, KeptList};
use rusty_components::{LodGroupComponent, LodShown};
use rusty_core::collections::{Map, Set};
use rusty_scene::Scene;

/// The level shown, the one it fades to, the steps left.
pub(super) type Shown = (Option<usize>, Option<(Option<usize>, u8)>);

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Group {
    id: u32,
    pub lod: LodGroupComponent,
    at: Vec3,
    /// Metres, scaled.
    size: f32,
}

impl Group {
    /// `None` for an inactive one, which hides nothing.
    fn of(scene: &Scene, id: u32) -> Option<Self> {
        if !scene.world.is_active_in_hierarchy(id) {
            return None;
        }
        let lod = scene.world.lod_group(id)?.clone();
        let mut group = Self {
            id,
            lod,
            at: Vec3::ZERO,
            size: 0.0,
        };
        group.place(scene);
        Some(group)
    }

    fn place(&mut self, scene: &Scene) {
        let world = scene.world.local_to_world(self.id);
        self.at = world.w_axis.truncate();
        self.size = self.lod.size * max_scale(world);
    }

    pub(super) fn shown(&self, eye: &Eye) -> Shown {
        let height = eye
            .lens
            .relative_height(self.size, self.at.distance(eye.at));
        drawn(match eye.fades {
            true => self.lod.shown_at(height),
            false => LodShown {
                level: self.lod.level_at(height),
                fade: None,
            },
        })
    }

    pub(super) fn renderers_of(&self, level: Option<usize>) -> &[u32] {
        let level = level.and_then(|i| self.lod.levels.get(i));
        level.map_or(&[], |l| &l.renderers)
    }

    /// Each renderer `shown` does not draw whole, `None` for one it hides.
    fn parts(&self, (level, fade): Shown, mut part: impl FnMut(u32, Option<u8>)) {
        let into = fade.and_then(|(to, _)| to);
        let (out, into) = (self.renderers_of(level), self.renderers_of(into));
        for r in self.lod.renderers() {
            match (out.contains(&r), into.contains(&r), fade) {
                (false, false, _) => part(r, None),
                (true, false, Some((_, steps))) => part(r, Some(steps)),
                (false, true, Some((_, steps))) => part(r, Some(steps | FADE_IN)),
                _ => {}
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Eye {
    pub at: Vec3,
    pub lens: Lens,
    pub fades: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Pick {
    pub hidden: Set<u32>,
    pub fades: BTreeMap<u32, u8>,
}

impl Pick {
    fn add(&mut self, group: &Group, shown: Shown) {
        group.parts(shown, |r, fade| match fade {
            Some(fade) => drop(self.fades.insert(r, fade)),
            None => drop(self.hidden.insert(r)),
        });
    }

    /// Undoes [`Self::add`], unless `shared`.
    fn remove(&mut self, group: &Group, shown: Shown) {
        group.parts(shown, |r, fade| match fade {
            Some(_) => drop(self.fades.remove(&r)),
            None => drop(self.hidden.remove(&r)),
        });
    }
}

#[derive(Debug)]
struct Last {
    eye: Eye,
    shown: Vec<Shown>,
    pick: Arc<Pick>,
    /// New whenever `pick` changed.
    stamp: u64,
}

pub(crate) enum LodDirty {
    Rebuild,
    /// Changed in any way, groups or not.
    Ids(BTreeSet<u32>),
}

#[derive(Debug, Default)]
pub(crate) struct Groups {
    list: Vec<Group>,
    at: Map<u32, u32>,
    /// Two groups list one renderer.
    shared: bool,
    finest: Arc<Pick>,
    last: Option<Last>,
}

/// Never given twice.
pub(crate) fn fresh_stamp() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Relaxed)
}

impl Groups {
    pub(crate) fn of(scene: &Scene) -> Self {
        remade(KeptList::LodGroups);
        let ids = scene.world.ids_with_lod_group().into_iter();
        let list: Vec<Group> = ids.filter_map(|id| Group::of(scene, id)).collect();
        let at = list.iter().zip(0..).map(|(g, i)| (g.id, i)).collect();
        let mut owners = Map::default();
        let shared = list.iter().any(|g| {
            let mut listed = g.lod.renderers();
            listed.any(|r| *owners.entry(r).or_insert(g.id) != g.id)
        });
        let mut finest = Pick::default();
        for group in &list {
            finest.add(group, (Some(0), None));
        }
        Self {
            list,
            at,
            shared,
            finest: Arc::new(finest),
            last: None,
        }
    }

    pub(crate) fn follow(&mut self, scene: &Scene, dirty: LodDirty) {
        let LodDirty::Ids(ids) = dirty else {
            *self = Self::of(scene);
            return;
        };
        for id in ids {
            let held = self.at.get(&id).copied();
            let active = scene.world.has_lod_group(id) && scene.world.is_active_in_hierarchy(id);
            match held.filter(|_| active) {
                Some(at) => self.list[at as usize].place(scene),
                None if held.is_some() || active => {
                    *self = Self::of(scene);
                    return;
                }
                None => continue,
            }
            // The eye may stand still while the group moved.
            if let Some(last) = &mut self.last {
                last.eye.at = Vec3::NAN;
            }
        }
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = &Group> {
        self.list.iter()
    }

    pub(super) fn finest(&self) -> Arc<Pick> {
        self.finest.clone()
    }

    pub(super) fn pick(&self, eye: &Eye) -> Pick {
        let mut pick = Pick::default();
        for group in &self.list {
            pick.add(group, group.shown(eye));
        }
        pick
    }

    /// [`Self::pick`], writing only the groups that changed since the last, with its stamp.
    pub(super) fn follow_eye(&mut self, eye: Eye) -> (Arc<Pick>, u64) {
        let Some(last) = &mut self.last else {
            remade(KeptList::LodPick);
            return self.start(eye);
        };
        if last.eye == eye {
            return (last.pick.clone(), last.stamp);
        }
        remade(KeptList::LodPick);
        last.eye = eye;
        let mut changed = false;
        for (group, was) in self.list.iter().zip(&mut last.shown) {
            let now = group.shown(&eye);
            if *was == now {
                continue;
            }
            if self.shared {
                return self.start(eye);
            }
            let pick = Arc::make_mut(&mut last.pick);
            pick.remove(group, *was);
            pick.add(group, now);
            (*was, changed) = (now, true);
        }
        if changed {
            last.stamp = fresh_stamp();
        }
        (last.pick.clone(), last.stamp)
    }

    fn start(&mut self, eye: Eye) -> (Arc<Pick>, u64) {
        let last = Last {
            eye,
            shown: self.list.iter().map(|g| g.shown(&eye)).collect(),
            pick: Arc::new(self.pick(&eye)),
            stamp: fresh_stamp(),
        };
        let made = (last.pick.clone(), last.stamp);
        self.last = Some(last);
        made
    }

    #[cfg(test)]
    pub(crate) fn lists_as(&self, other: &Self) -> bool {
        let alike = (self.shared, &self.finest) == (other.shared, &other.finest);
        alike && self.list == other.list && self.at == other.at
    }
}

#[cfg(test)]
#[path = "groups_tests.rs"]
mod tests;
