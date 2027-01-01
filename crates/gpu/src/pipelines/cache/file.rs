//! stored-format: a header (magic, who made it, the data's length and hash), then the cache's data

use std::io::{self, Read};
use std::path::Path;

use rusty_core::hash::{content, Content};

const MAGIC: [u8; 8] = *b"RUSTYPC1";
const HEADER: usize = 32;

/// A larger file is started afresh from what the run builds, so the pipelines of shaders that
/// no longer exist go with it.
pub(super) const MAX_BYTES: u64 = 256 << 20;

/// The adapter, its driver and this machine. The machine's id is one a file made elsewhere (in a
/// project someone shared) cannot name, and the driver is never handed such a file.
pub(super) fn maker(info: &wgpu::AdapterInfo) -> u64 {
    let machine = std::fs::read("/etc/machine-id").unwrap_or_default();
    maker_on(&machine, info)
}

fn maker_on(machine: &[u8], info: &wgpu::AdapterInfo) -> u64 {
    let mut id = Content::default();
    let numbers = [info.vendor, info.device].map(u32::to_le_bytes).concat();
    for part in [
        machine,
        &numbers,
        info.name.as_bytes(),
        info.driver.as_bytes(),
        info.driver_info.as_bytes(),
    ] {
        id.write(&(part.len() as u64).to_le_bytes());
        id.write(part);
    }
    id.finish()
}

fn header(maker: u64, data: &[u8]) -> [u8; HEADER] {
    let mut hash = Content::default();
    hash.write(&maker.to_le_bytes());
    hash.write(data);
    let mut out = [0; HEADER];
    out[..8].copy_from_slice(&MAGIC);
    // A hash of the maker, so the file does not give away what makes one.
    out[8..16].copy_from_slice(&content(&maker.to_le_bytes()).to_le_bytes());
    out[16..24].copy_from_slice(&(data.len() as u64).to_le_bytes());
    out[24..].copy_from_slice(&hash.finish().to_le_bytes());
    out
}

/// `None` for any file but a whole one `maker` wrote, of at most `max` bytes.
pub(super) fn read(path: &Path, maker: u64, max: u64) -> Option<Vec<u8>> {
    let file = std::fs::File::open(path).ok()?;
    let mut bytes = Vec::new();
    file.take(max + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 > max {
        log::info!(
            "[Render] {} is past {} MB: started afresh",
            path.display(),
            max >> 20
        );
        return None;
    }
    if bytes.len() < HEADER {
        return None;
    }
    let data = bytes.split_off(HEADER);
    (bytes == header(maker, &data)).then_some(data)
}

/// Whole or not at all: of two processes writing, the last one's file stands.
pub(super) fn write(path: &Path, maker: u64, data: &[u8]) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let bytes = [&header(maker, data)[..], data].concat();
    // lint: allow(asset-write) the renderer's own cache, not read by a path-keyed cache
    rusty_core::fs::write_cache(path, &bytes)
}

#[cfg(test)]
#[path = "file_tests.rs"]
mod tests;
