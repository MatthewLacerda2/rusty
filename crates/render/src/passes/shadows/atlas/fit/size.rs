use super::super::plan::MIN_TILE;

/// A power of two of the smallest tiles: a square, or two side by side. The next size up holds
/// every tile of this one at its place (`alloc`'s Z-order).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct AtlasSize {
    /// Of its cells.
    log2: u32,
}

impl AtlasSize {
    /// 512², 2 MB: the largest tile fits.
    pub(crate) const LEAST: Self = Self { log2: 4 };
    /// 8192², 512 MB: the device's widest texture.
    pub(crate) const MOST: Self = Self { log2: 12 };
    /// 2048², 32 MB: a bake's, and with no word of the card.
    pub(crate) const UNSAID: Self = Self { log2: 8 };

    /// `side` texels, a power of two.
    pub(crate) fn of_side(side: u32) -> Self {
        let log2 = 2 * (side.max(MIN_TILE) / MIN_TILE).ilog2();
        Self { log2 }.clamp(Self::LEAST, Self::MOST)
    }

    /// The smallest with room for `cells`.
    pub(crate) fn holding(cells: u64) -> Self {
        let log2 = cells.max(1).next_power_of_two().ilog2();
        Self { log2 }.clamp(Self::LEAST, Self::MOST)
    }

    /// The largest of at most `bytes`, or the least there is.
    pub(crate) fn within(bytes: u64) -> Self {
        let sizes = (Self::LEAST.log2..=Self::MOST.log2).map(|log2| Self { log2 });
        let fits = sizes.rev().find(|size| size.bytes() <= bytes);
        fits.unwrap_or(Self::LEAST)
    }

    pub(crate) fn cells(self) -> u32 {
        1 << self.log2
    }

    /// Width and height, in texels.
    pub(crate) fn extent(self) -> [u32; 2] {
        let [w, h] = [self.log2.div_ceil(2), self.log2 / 2];
        [MIN_TILE << w, MIN_TILE << h]
    }

    /// Both textures'.
    pub(crate) fn bytes(self) -> u64 {
        cell_bytes(self.cells().into())
    }
}

pub(crate) fn cell_bytes(cells: u64) -> u64 {
    // Two of `Depth32Float`.
    cells * u64::from(MIN_TILE).pow(2) * 2 * 4
}
