//! What a ghost needs that leaves the World with its piece, noted as the piece arrives.

use std::collections::{BTreeMap, BTreeSet};

use glam::{Mat4, Vec3};

use super::StandIns;
use crate::gpu::lightmaps::{Lightmaps, PartLists};
use crate::lod::{max_scale, screen_height, Lens, LodSelection};
use crate::scene::{ObjectTable, RenderObject};
use rusty_components::LodGroupComponent;
use rusty_scene::{Camera, Scene, SceneId};

#[derive(Default)]
pub(super) struct Kept {
    lods: Vec<(LodGroupComponent, Mat4)>,
    /// The floating origin's, as `lods`' places were noted.
    shift: Vec3,
    lists: [Vec<String>; 3],
    /// Each member's page within `lists`, scale and offset.
    entries: BTreeMap<u32, (u32, [f32; 4])>,
}

impl Kept {
    pub(super) fn of(scene: &Scene, handle: u32, members: &[u32], shift: Vec3) -> Self {
        let world = &scene.world;
        let groups = members
            .iter()
            .filter(|&&id| world.is_active_in_hierarchy(id));
        let lods = groups.filter_map(|&id| {
            let group = world.lod_group(id)?.clone();
            Some((group, world.local_to_world(id)))
        });
        let mut kept = Self {
            lods: lods.collect(),
            shift,
            ..Self::default()
        };
        let parts = scene.lightmaps.parts();
        let Some(at) = parts.iter().position(|p| p.handle == handle) else {
            return kept;
        };
        let first: usize = parts[..at].iter().map(|p| p.pages).sum();
        let entries = members.iter().filter_map(|&id| scene.lightmaps.get(id));
        let own = entries.filter_map(|e| {
            let page = e.page.checked_sub(first as u32)?;
            Some((e.entity, (page, e.scale_offset)))
        });
        kept.entries = own.collect();
        if !kept.entries.is_empty() {
            kept.lists = scene.lightmaps.part_lists()[at].map(<[String]>::to_vec);
        }
        kept
    }

    pub(super) fn lit(&self) -> bool {
        !self.entries.is_empty()
    }

    pub(super) fn lists(&self) -> PartLists<'_> {
        self.lists.each_ref().map(Vec::as_slice)
    }

    pub(super) fn pages(&self) -> u32 {
        self.lists[0].len() as u32
    }

    /// One level of each group, with no cross-fade.
    pub(super) fn select(&self, camera: &Camera, shift: Vec3, lod: &mut LodSelection) {
        let lens = Lens::of(camera);
        for (group, world) in &self.lods {
            let mut world = *world;
            world.w_axis += (shift - self.shift).extend(0.0);
            let height = screen_height(group.size * max_scale(world), camera.position, lens, world);
            let level = group.level_at(height).and_then(|i| group.levels.get(i));
            let shown: BTreeSet<u32> = level.iter().flat_map(|l| l.renderers.clone()).collect();
            group
                .renderers()
                .filter(|r| !shown.contains(r))
                .for_each(|r| lod.hide(r));
        }
    }

    /// Unlit while its page is not bound.
    pub(super) fn relight(
        &self,
        (id, object): &(u32, RenderObject),
        base: Option<u32>,
        lightmaps: &Lightmaps,
        objects: &mut ObjectTable,
    ) {
        let Some(&(page, st)) = self.entries.get(id) else {
            return;
        };
        let at = base.map(|base| base + page);
        let bound = at.and_then(|at| Some((at, lightmaps.page(at)?)));
        let mut data = *objects.get(object.slot);
        data.lightmap_page = bound.map_or(0, |(at, _)| at + 1);
        data.lightmap_directional = u32::from(bound.is_some_and(|(_, p)| p.directional));
        data.lightmap_st = bound.map_or([0.0; 4], |(_, p)| st.map(|v| v * p.scale));
        objects.write(object.slot, data);
    }
}

impl StandIns {
    /// To bind after the scene's `first_free` pages: the unload cut them from its set.
    pub(crate) fn leaving_lightmaps(
        &mut self,
        scene: &Scene,
        first_free: u32,
    ) -> Vec<PartLists<'_>> {
        let Some(world) = self.world.as_mut().filter(|w| w.scene == scene.id()) else {
            return Vec::new();
        };
        let mut at = first_free;
        for (file, piece) in world.files.iter().zip(&mut world.pieces) {
            let gone = || scene.loaded.handle_of(&file.piece).is_none();
            let leaving = !piece.ghosts.is_empty() || (piece.members.is_some() && gone());
            piece.lightmap_base = (leaving && piece.kept.lit()).then_some(at);
            if piece.lightmap_base.is_some() {
                at += piece.kept.pages();
            }
        }
        let held = world.pieces.iter().filter(|p| p.lightmap_base.is_some());
        held.map(|p| p.kept.lists()).collect()
    }

    /// Needs the frame's lightmaps bound.
    pub(super) fn relight_ghosts(&self, lightmaps: &Lightmaps, objects: &mut ObjectTable) {
        for piece in self.world.iter().flat_map(|w| &w.pieces) {
            for ghost in &piece.ghosts {
                piece
                    .kept
                    .relight(ghost, piece.lightmap_base, lightmaps, objects);
            }
        }
    }

    /// A member or ghost keeps what it binds past its despawn.
    pub(crate) fn holds(&self, scene: SceneId, id: u32) -> bool {
        let world = self.world.as_ref().filter(|w| w.scene == scene);
        world.iter().flat_map(|w| &w.pieces).any(|p| {
            p.members.as_ref().is_some_and(|m| m.contains(&id))
                || p.ghosts.iter().any(|&(ghost, _)| ghost == id)
        })
    }

    pub(crate) fn ghost_materials(&self) -> impl Iterator<Item = usize> + '_ {
        let pieces = self.world.iter().flat_map(|w| &w.pieces);
        let ghosts = pieces.flat_map(|p| &p.ghosts);
        ghosts.flat_map(|(_, o)| o.slots.iter().map(|s| s.key.material))
    }

    /// Its records and groups are gone: the next frame ends every fade.
    pub(crate) fn forget_scene(&mut self, id: SceneId) {
        if let Some(world) = self.world.as_mut().filter(|w| w.scene == id) {
            world.seen = None;
        }
    }
}
