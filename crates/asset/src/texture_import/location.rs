//! Compressed copies live in the import cache, named source plus [`CACHE_SUFFIX`].

use std::path::{Path, PathBuf};

/// `pub` as a test hook: `render`'s upload tests find a copy by it.
pub fn cache_file(source: &Path) -> Result<PathBuf, String> {
    crate::convert::cache_location_as(source, CACHE_SUFFIX).map_err(|e| e.to_string())
}

pub fn cache_path_in(root: &Path, image: &Path) -> PathBuf {
    crate::convert::cache_path_as(root, image, CACHE_SUFFIX)
}

pub const CACHE_SUFFIX: &str = ".bctex";
