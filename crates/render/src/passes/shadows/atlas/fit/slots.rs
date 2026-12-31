use super::super::alloc::end;
use super::super::slot::Slot;
use super::super::slots::ShadowSlots;
use super::AtlasSize;
use rusty_scene::SceneId;

impl ShadowSlots {
    pub(crate) fn of_scene(&self, scene: SceneId) -> Option<&Self> {
        (self.scene == Some(scene)).then_some(self)
    }

    pub(super) fn settled(&self, id: u32, faces: u32) -> Option<u32> {
        let slot = self.slots.get(&id).filter(|slot| slot.fits(faces))?;
        Some(slot.settled)
    }

    /// `(id, cells)`.
    pub(super) fn held(&self) -> impl Iterator<Item = (u32, u32)> + '_ {
        self.slots.iter().map(|(&id, slot)| (id, slot.cells()))
    }

    /// The least size that holds the tiles of the last plan's lamps where they are.
    pub(crate) fn in_view(&self) -> AtlasSize {
        let seen = self.slots.values().filter(|slot| slot.seen == self.frame);
        AtlasSize::holding(seen.map(last).max().unwrap_or(0).into())
    }

    /// The lamps out of view give up the tiles that reach past `size`.
    pub(crate) fn vacate(&mut self, size: AtlasSize) {
        let now = self.frame;
        self.evict_past(size, |slot| slot.seen < now);
    }

    /// Every tile that fits stays where it is; in a larger atlas a halved one may grow at once.
    pub(crate) fn refit(&mut self, size: AtlasSize) {
        if size.cells() > self.grid.cells() {
            (self.slots.values_mut()).for_each(|slot| slot.cramped = None);
        }
        self.evict_past(size, |_| true);
        self.grid.resize(size);
    }

    fn evict_past(&mut self, size: AtlasSize, of: impl Fn(&Slot) -> bool) {
        let past = |slot: &Slot| of(slot) && last(slot) > size.cells();
        let past: Vec<u32> = (self.slots.iter())
            .filter(|(_, slot)| past(slot))
            .map(|(&id, _)| id)
            .collect();
        past.into_iter().for_each(|id| self.evict(id));
    }
}

/// The cell after its last tile's last.
fn last(slot: &Slot) -> u32 {
    let ends = slot.origins.iter().map(|&origin| end(origin, slot.size));
    ends.max().unwrap_or(0)
}
