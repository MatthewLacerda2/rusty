//! Test hooks: a graph written by hand, whose spans stand in for a bake's colliders.

use std::collections::BTreeSet;

use super::super::region::CellRect;
use crate::{NavSpan, NavigationGraph, SpanGrid, TileKey};

impl NavigationGraph {
    /// The polygons over the column rebuilt. A baked graph starts from no span (`by_hand`).
    #[doc(hidden)]
    pub fn set_column(&mut self, gx: i32, gz: i32, spans: &[NavSpan]) {
        self.hand_mut().set_column(gx, gz, spans);
        let region = CellRect {
            x0: gx,
            z0: gz,
            x1: gx,
            z1: gz,
        };
        let keys = self.tiles.keys_over(self.polygon_rect(region)).collect();
        self.rebuild_hand(&keys);
    }

    /// Every polygon rebuilt after.
    #[doc(hidden)]
    pub fn edit_spans(&mut self, edit: impl FnOnce(&mut SpanGrid)) {
        edit(self.hand_mut());
        self.rebuild_all_polygons();
    }

    fn hand_mut(&mut self) -> &mut SpanGrid {
        if self.hand.is_none() {
            self.hand = Some(Box::new(SpanGrid::like(self)));
        }
        self.hand.as_mut().expect("just written")
    }

    /// From the spans its bake of `scene` makes.
    #[doc(hidden)]
    pub fn by_hand(&mut self, scene: &rusty_scene::Scene) {
        self.hand = Some(Box::new(self.baked_spans(scene)));
        self.bake_state = None;
    }

    #[doc(hidden)]
    pub fn hand_spans(&self) -> Option<&SpanGrid> {
        self.hand.as_deref()
    }

    pub(crate) fn rebuild_all_polygons(&mut self) {
        let keys = self.tiles.keys_over(CellRect::all(self)).collect();
        self.rebuild_hand(&keys);
    }

    fn rebuild_hand(&mut self, keys: &BTreeSet<TileKey>) {
        let Some(hand) = self.hand.take() else {
            return;
        };
        self.install_meshes(hand.tile_meshes(keys));
        self.hand = Some(hand);
        self.index_links();
    }
}
