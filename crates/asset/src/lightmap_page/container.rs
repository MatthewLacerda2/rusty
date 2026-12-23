//! Per spec the level index runs largest first, the images smallest first.

use super::{Page, PageFormat};
use crate::ktx2::{self, HEADER_LEN, LEVEL_ENTRY_LEN, MAGIC};

/// KTX 2.0 §3.9 `mipPadding`: lcm(block bytes, 4).
fn level_align(format: PageFormat) -> usize {
    match format {
        PageFormat::Bc6h => 16,
        PageFormat::Rgba8 => 4,
    }
}

pub fn write(page: &Page) -> Vec<u8> {
    let dfd = dfd(page.format);
    let dfd_at = HEADER_LEN + page.levels.len() * LEVEL_ENTRY_LEN;
    let data_at = dfd_at + dfd.len();
    let mut out = vec![0u8; data_at];
    out[0..12].copy_from_slice(&MAGIC);
    let words = [
        page.format.vk_format(),
        1, // typeSize, 1 for both formats
        page.edge,
        page.edge,
        0, // pixelDepth: 2D
        0, // layerCount: no array
        1, // faceCount
        page.levels.len() as u32,
        0, // supercompressionScheme: none
        dfd_at as u32,
        dfd.len() as u32,
        0, // kvdByteOffset
        0, // kvdByteLength
    ];
    for (i, w) in words.iter().enumerate() {
        put(&mut out, 12 + 4 * i, &w.to_le_bytes());
    }
    out[dfd_at..data_at].copy_from_slice(&dfd);
    for (i, level) in page.levels.iter().enumerate().rev() {
        out.resize(out.len().next_multiple_of(level_align(page.format)), 0);
        let at = HEADER_LEN + i * LEVEL_ENTRY_LEN;
        let (offset, len) = (out.len() as u64, level.len() as u64);
        put(&mut out, at, &offset.to_le_bytes());
        put(&mut out, at + 8, &len.to_le_bytes());
        put(&mut out, at + 16, &len.to_le_bytes());
        out.extend_from_slice(level);
    }
    out
}

pub fn read(bytes: &[u8]) -> Result<Page, String> {
    let (head, levels) = ktx2::read(bytes)?;
    let format = PageFormat::ALL
        .into_iter()
        .find(|f| f.vk_format() == head.vk_format)
        .ok_or_else(|| format!("format {} is not a lightmap page's", head.vk_format))?;
    let edge = head.width;
    let flat = head.depth == 0 && head.layers == 0 && head.faces == 1;
    if head.height != edge || !flat || head.supercompression != 0 {
        return Err("not a square, flat, uncompressed 2D page".into());
    }
    if head.levels > super::max_levels(edge) {
        return Err(format!("{} levels for a {edge}² page", head.levels));
    }
    for (l, level) in levels.iter().enumerate() {
        let want = format.level_len(edge >> l);
        if level.len() != want {
            return Err(format!("level {l} holds {} bytes, not {want}", level.len()));
        }
    }
    let levels = levels.into_iter().map(<[u8]>::to_vec).collect();
    Ok(Page {
        format,
        edge,
        levels,
    })
}

/// Bit offset, bit length less one, channel, upper bound.
type Sample = (u32, u32, u32, u32);

/// Linear transfer: lightmaps hold linear light and raw directions.
fn dfd(format: PageFormat) -> Vec<u8> {
    let (model, block_dims, plane0, samples): (u32, u32, u32, &[Sample]) = match format {
        // KHR_DF_MODEL_BC6H; channel 0 with KHR_DF_SAMPLE_DATATYPE_FLOAT.
        PageFormat::Bc6h => (133, 3 | (3 << 8), 16, &[(0, 127, 0x80, u32::MAX)]),
        // KHR_DF_MODEL_RGBSDA; channels R, G, B and A (15), each a byte.
        PageFormat::Rgba8 => (
            1,
            0,
            4,
            &[
                (0, 7, 0, 255),
                (8, 7, 1, 255),
                (16, 7, 2, 255),
                (24, 7, 15, 255),
            ],
        ),
    };
    let block = 24 + 16 * samples.len() as u32;
    let mut words = vec![
        4 + block,                    // dfdTotalSize
        0,                            // vendorId and descriptorType: Khronos, basic
        2 | (block << 16),            // versionNumber 2, descriptorBlockSize
        model | (1 << 8) | (1 << 16), // model, primaries BT.709, transfer linear
        block_dims,                   // each dimension less one
        plane0,                       // bytesPlane0
        0,                            // bytesPlane4..7
    ];
    for &(offset, len, channel, upper) in samples {
        words.extend([offset | (len << 16) | (channel << 24), 0, 0, upper]);
    }
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}

fn put(out: &mut [u8], at: usize, bytes: &[u8]) {
    out[at..at + bytes.len()].copy_from_slice(bytes);
}
