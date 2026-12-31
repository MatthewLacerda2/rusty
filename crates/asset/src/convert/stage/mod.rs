//! The swap: (1) the converter stages; (2) old stamp removed, then the `.glb` renamed over
//! the old one; (3) new stamp written (earlier, it would bless the old `.glb`); (4) `clear`.

mod clear;
pub(in crate::convert) mod hook;
mod note;

pub(in crate::convert) use note::write;

use super::{record, stamp_path, write_error, Converted, Converter, ImportError};
use hook::{at, Step};
use rusty_core::fs;
use std::path::{Path, PathBuf};

/// Where one conversion writes: plain files, in a fresh folder of its own.
pub struct Staging {
    pub glb: PathBuf,
    pub out: PathBuf,
}

const STAGING: &str = "staging";

pub(super) fn convert(
    converter: &Converter,
    source: &Path,
    out: &Path,
    stamp: &str,
) -> Result<Converted, ImportError> {
    let (dir, name) = clear::split(out);
    // Beside the cache, on its filesystem, so every move of the swap is a rename.
    let staging = fs::unique_sibling(&dir.join(format!(".{name}")), STAGING);
    std::fs::create_dir(&staging).map_err(|e| write_error(&staging, &e))?;
    let to = Staging {
        glb: staging.join(&name),
        out: out.to_path_buf(),
    };
    at(Step::Staged);
    let result = (converter.convert)(source, &to)
        .and_then(|converted| swap(&to, &record(stamp, &converted)).map(|()| converted));
    let _ = std::fs::remove_dir_all(&staging);
    let converted = result?;
    at(Step::Stamped);
    note::swapped_in(source, out);
    clear::clear(&dir, &name);
    Ok(converted)
}

fn swap(to: &Staging, record: &str) -> Result<(), ImportError> {
    let stamp_path = stamp_path(&to.out);
    remove_file(&stamp_path)
        // lint: allow(atomic-write) step 2 of the swap: one rename
        .and_then(|()| std::fs::rename(&to.glb, &to.out))
        .map_err(|e| write_error(&to.out, &e))?;
    at(Step::GlbIn);
    // lint: allow(asset-write) the conversion stamp; `note` notes the `.glb` and source after the swap
    fs::write_atomic(&stamp_path, record.as_bytes()).map_err(|e| write_error(&stamp_path, &e))
}

fn remove_file(path: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}
