use std::collections::BTreeMap;
use std::sync::Arc;

use rusty_asset::MapRef;

enum Held<T> {
    Read(Arc<T>),
    /// `existed`: its file would not decode, so only a write brings it back.
    Failed {
        existed: bool,
    },
}

/// Each map read once, until its file is written or, for a missing one, appears.
pub(super) struct Maps<T>(BTreeMap<String, Held<T>>);

impl<T> Default for Maps<T> {
    fn default() -> Self {
        Self(BTreeMap::new())
    }
}

impl<T> Maps<T> {
    pub(super) fn get(
        &mut self,
        map: &MapRef,
        read: impl FnOnce(&MapRef) -> Option<T>,
    ) -> Option<Arc<T>> {
        let held = self.0.entry(map.as_str().to_owned()).or_insert_with(|| {
            // Before the read: a file landing during it is retried.
            let existed = there(map);
            read(map).map_or(Held::Failed { existed }, |read| Held::Read(Arc::new(read)))
        });
        match held {
            Held::Read(read) => Some(read.clone()),
            Held::Failed { .. } => None,
        }
    }

    pub(super) fn forget(&mut self, stale: impl Fn(&str) -> bool) {
        self.0.retain(|map, _| !stale(map));
    }

    /// Hands back the missing maps whose file is there now.
    pub(super) fn retry(&mut self) {
        self.0.retain(|map, held| {
            !matches!(held, Held::Failed { existed: false }) || !there(&MapRef::from(map.as_str()))
        });
    }
}

fn there(map: &MapRef) -> bool {
    map.file().is_some_and(|file| file.exists())
}
