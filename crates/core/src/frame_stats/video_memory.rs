//! Video memory, all in bytes.

use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct CardMemory {
    pub total: u64,
    /// To this process; `None` where the driver does not say.
    pub free: Option<u64>,
    /// By this process.
    pub used: Option<u64>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct MemoryPart {
    pub name: &'static str,
    pub held: u64,
    pub limit: Option<u64>,
    /// With no limit; `None` while nobody asks.
    pub wanted: Option<u64>,
}

pub const MEMORY_PARTS: usize = 9;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct VideoMemory {
    /// `None` on a card that cannot say.
    pub card: Option<CardMemory>,
    pub parts: [MemoryPart; MEMORY_PARTS],
}

impl VideoMemory {
    /// What the driver counts and no part does. Below zero while the parts, this frame's, have
    /// grown past the card's last reading.
    pub fn other(&self) -> Option<i64> {
        let parts: u64 = self.parts.iter().map(|p| p.held).sum();
        Some(self.card?.used? as i64 - parts as i64)
    }
}

/// Drawn frames [`super::FrameStats::ask`] lasts.
pub(super) const ASKED_FRAMES: u32 = 120;
