//! Every number a file states is checked before it is used. The `ktx2` crate panics on a
//! corrupt file, so only tests name it, as an outside reader of what the engine writes.

use std::ops::Range;

pub const MAGIC: [u8; 12] = [
    0xAB, 0x4B, 0x54, 0x58, 0x20, 0x32, 0x30, 0xBB, 0x0D, 0x0A, 0x1A, 0x0A,
];
pub const HEADER_LEN: usize = 80;
pub const LEVEL_ENTRY_LEN: usize = 24;
/// Past any page or cube a GPU takes, and low enough that no level's length overflows.
pub const MAX_EDGE: u32 = 1 << 15;

pub type Refusal = &'static str;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Header {
    pub vk_format: u32,
    pub width: u32,
    pub height: u32,
    pub depth: u32,
    pub layers: u32,
    pub faces: u32,
    /// At least 1, and no more than the larger edge has.
    pub levels: u32,
    pub supercompression: u32,
}

impl Header {
    pub fn read(bytes: &[u8]) -> Result<Self, Refusal> {
        let bytes = (bytes.get(..HEADER_LEN)).ok_or("it is shorter than a KTX2 header")?;
        if bytes[..MAGIC.len()] != MAGIC {
            return Err("it is not a KTX2 file");
        }
        let word = |at: usize| {
            u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
        };
        let header = Self {
            vk_format: word(12),
            width: word(20),
            height: word(24),
            depth: word(28),
            layers: word(32),
            faces: word(36),
            levels: word(40).max(1),
            supercompression: word(44),
        };
        let edge = header.width.max(header.height);
        if header.width == 0 || edge > MAX_EDGE {
            return Err("its edge is zero or larger than a GPU takes");
        }
        if header.levels > u32::BITS - edge.leading_zeros() {
            return Err("it states more mip levels than its size has");
        }
        Ok(header)
    }

    pub fn index_len(&self) -> usize {
        self.levels as usize * LEVEL_ENTRY_LEN
    }

    /// Largest first, all inside `file_len` bytes. Whether a level's length is its format's is
    /// the caller's to check.
    pub fn level_ranges(&self, index: &[u8], file_len: u64) -> Result<Vec<Range<usize>>, Refusal> {
        let index = (index.get(..self.index_len())).ok_or("its level index is cut short")?;
        let (entries, _) = index.as_chunks::<LEVEL_ENTRY_LEN>();
        (entries.iter())
            .map(|entry| {
                let (words, _) = entry.as_chunks::<8>();
                let [start, len] = [words[0], words[1]].map(u64::from_le_bytes);
                let end = start.checked_add(len).filter(|&end| end <= file_len);
                let end = end.ok_or("a level lies past the file's end")?;
                let at = |offset| usize::try_from(offset).map_err(|_| "it is too large");
                Ok(at(start)?..at(end)?)
            })
            .collect()
    }
}

/// The levels largest first.
pub fn read(bytes: &[u8]) -> Result<(Header, Vec<&[u8]>), Refusal> {
    let header = Header::read(bytes)?;
    let ranges = header.level_ranges(&bytes[HEADER_LEN..], bytes.len() as u64)?;
    Ok((header, ranges.into_iter().map(|r| &bytes[r]).collect()))
}
