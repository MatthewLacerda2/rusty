use rusty_asset::lightmap_page::max_levels;
use rusty_asset::texture_import::blocks_len;

use crate::lighting::settings::MAX_PAGE;

/// Unlit, so the stand-in is lit live. Each page's levels run largest first, as many in both.
#[derive(Clone, Debug, PartialEq)]
pub struct Atlas {
    pub edge: u32,
    /// Base colour: BC7, sRGB.
    pub base: Vec<Vec<u8>>,
    /// Linear light: BC6H. `None` where nothing glows.
    pub emission: Option<Vec<Vec<u8>>>,
}

impl Atlas {
    /// Either page's: both formats hold a block in 16 bytes.
    pub(super) fn level_len(edge: u32) -> usize {
        blocks_len(edge, edge, 16)
    }

    pub(super) fn pages(&self) -> impl Iterator<Item = &Vec<Vec<u8>>> {
        std::iter::once(&self.base).chain(&self.emission)
    }

    pub fn gpu_bytes(&self) -> usize {
        self.pages().flatten().map(Vec::len).sum()
    }

    pub(super) fn check(&self) -> Result<(), String> {
        let count = self.base.len();
        check_shape(self.edge, count)?;
        for (name, page) in ["base colour", "emission"].into_iter().zip(self.pages()) {
            if page.len() != count {
                return Err(format!("{} {name} levels beside {count}", page.len()));
            }
            for (l, level) in page.iter().enumerate() {
                let want = Self::level_len(self.edge >> l);
                if level.len() != want {
                    let len = level.len();
                    return Err(format!("{name} level {l} holds {len} bytes, not {want}"));
                }
            }
        }
        Ok(())
    }
}

/// Checked before a level's length is worked out from them, which a huge edge overflows.
pub(super) fn check_shape(edge: u32, levels: usize) -> Result<(), String> {
    let most = max_levels(edge) as usize;
    if edge > MAX_PAGE || !(1..=most).contains(&levels) {
        return Err(format!(
            "{levels} levels of a {edge}² atlas (an edge is a multiple of 4 up to {MAX_PAGE}, \
             each level a whole number of blocks)"
        ));
    }
    Ok(())
}
