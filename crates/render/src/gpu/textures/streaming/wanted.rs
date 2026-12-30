//! What the textures would take with no budget.

use super::plan::Candidate;
use crate::Renderer;

impl Candidate {
    /// The levels the screen can do without: none of them for a texture unseen lately.
    pub(super) fn needless(&self) -> u32 {
        let spare = self.pixels.map_or(f32::INFINITY, |_| self.spare(0));
        spare.max(0.0).min(self.most as f32) as u32
    }
}

impl Renderer {
    /// `held`, and every level left out that the screen can show; all of them where no budget
    /// holds. A level already resident counts, as the plan gives none up while there is room.
    pub(crate) fn wanted_textures(&self, held: u64) -> u64 {
        let streams = self.streams_textures();
        let list = &self.streaming.list;
        let streamed = (list.maps.iter().zip(&list.candidates)).map(|(map, c)| match streams {
            true => (map, c.needless()),
            false => (map, 0),
        });
        let lacking = streamed.chain(list.restores.iter().map(|map| (map, 0)));
        let bytes = |(map, needless): (&rusty_asset::MapRef, u32)| {
            let tex = self.gpu_textures.get(map)?;
            let dropped = tex.mips?.dropped;
            // Its file cannot be read again.
            if dropped <= needless || self.gave_up_on(map, tex) {
                return None;
            }
            let levels = tex.mips?.level_bytes(tex.texture.format());
            Some(
                levels[needless as usize..dropped as usize]
                    .iter()
                    .sum::<u64>(),
            )
        };
        held + lacking.filter_map(bytes).sum::<u64>()
    }
}
