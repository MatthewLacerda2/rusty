use std::collections::HashMap;

/// Cubes shaded per frame, the length of `refl_probes` in `engine/shaders/common.wgsl`: change
/// both together. Fewer on a GPU whose arrays hold less (`cap`).
pub(crate) const MAX_REFLECTION_PROBES: usize = 256;

/// In cubes: slots holding cubes that just left range, so pacing the budget's edge copies
/// nothing. The budget counts them.
pub(crate) const SPARE_SLOTS: usize = 2;

/// What a full array takes.
pub(crate) const LAYERS: u32 = 6 * (MAX_REFLECTION_PROBES + SPARE_SLOTS) as u32;

/// The cubes, spares aside, that an array of `layers` holds.
pub(crate) fn cap(layers: u32) -> usize {
    let cubes = (layers / 6) as usize;
    (cubes.saturating_sub(SPARE_SLOTS)).clamp(1, MAX_REFLECTION_PROBES)
}

#[derive(Debug, PartialEq)]
pub(crate) struct SlotPlan {
    pub slot_of: Vec<usize>,
    pub copies: Vec<usize>,
    pub capacity: usize,
}

#[derive(Debug, Default)]
pub(crate) struct SlotTable {
    paths: Vec<Option<String>>,
    /// `paths`, inverted.
    slots: HashMap<String, usize>,
    used: Vec<u64>,
    plans: u64,
}

impl SlotTable {
    pub(crate) fn plan(&mut self, wanted: &[&str], room: usize) -> SlotPlan {
        let needed = wanted.len().min(MAX_REFLECTION_PROBES);
        let wanted = &wanted[..needed];
        self.plans += 1;
        let len = self.paths.len();
        let fit = (needed + SPARE_SLOTS).min(room.max(needed));
        if needed > len || len > room.max(needed) || fit * 2 <= len {
            self.paths = wanted.iter().map(|p| Some(p.to_string())).collect();
            self.slots = (wanted.iter().enumerate())
                .map(|(slot, p)| (p.to_string(), slot))
                .collect();
            self.paths.resize(fit, None);
            self.used = vec![self.plans; fit];
            return SlotPlan {
                slot_of: (0..needed).collect(),
                copies: (0..needed).collect(),
                capacity: fit,
            };
        }
        let mut slot_of = vec![usize::MAX; needed];
        for (k, path) in wanted.iter().enumerate() {
            if let Some(slot) = self.slot_of(path) {
                slot_of[k] = slot;
                self.used[slot] = self.plans;
            }
        }
        let mut copies = Vec::new();
        for (k, path) in wanted.iter().enumerate() {
            if slot_of[k] != usize::MAX {
                continue;
            }
            let slot = (0..len)
                .filter(|&s| self.used[s] != self.plans)
                .min_by_key(|&s| (self.paths[s].is_some(), self.used[s]))
                .expect("needed <= capacity");
            self.used[slot] = self.plans;
            if let Some(old) = self.paths[slot].replace(path.to_string()) {
                self.slots.remove(&old);
            }
            self.slots.insert(path.to_string(), slot);
            slot_of[k] = slot;
            copies.push(slot);
        }
        SlotPlan {
            slot_of,
            copies,
            capacity: len,
        }
    }

    pub(crate) fn forget(&mut self, stale: impl Fn(&str) -> bool) {
        for slot in &mut self.paths {
            if slot.as_deref().is_some_and(&stale) {
                *slot = None;
            }
        }
        self.slots.retain(|path, _| !stale(path));
    }

    pub(crate) fn slot_of(&self, path: &str) -> Option<usize> {
        self.slots.get(path).copied()
    }

    pub(crate) fn holds_any(&self) -> bool {
        !self.slots.is_empty()
    }

    pub(crate) fn clear(&mut self) {
        self.paths.clear();
        self.slots.clear();
        self.used.clear();
    }
}

#[cfg(test)]
#[path = "slots_tests.rs"]
mod slots_tests;
