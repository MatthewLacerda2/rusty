//! Loading a manifest: every refusal names the piece (or the base) it is about.

use std::path::Path;

use rusty_core::paths;

use super::manifest::{Piece, WorldManifest};

impl WorldManifest {
    /// Reads `manifest` (a project-relative path) and checks it against the project's
    /// files. The first problem found is the error, as a message naming the piece.
    pub fn load(project: &Path, manifest: &str) -> Result<Self, String> {
        Self::read(project, manifest, |_| {})
    }

    /// [`load`](Self::load) without the stand-ins, for the bake that writes them again: one
    /// it lists may be gone.
    pub fn load_unbaked(project: &Path, manifest: &str) -> Result<Self, String> {
        Self::read(project, manifest, |world| {
            world.pieces.iter_mut().for_each(|p| p.stand_in = None);
        })
    }

    fn read(project: &Path, manifest: &str, keep: fn(&mut Self)) -> Result<Self, String> {
        let file = project.join(manifest);
        let text = std::fs::read_to_string(&file)
            .map_err(|e| format!("world manifest {manifest}: {e}"))?;
        let mut parsed: Self =
            serde_json::from_str(&text).map_err(|e| format!("world manifest {manifest}: {e}"))?;
        keep(&mut parsed);
        let folder = Path::new(manifest).parent().unwrap_or(Path::new(""));
        parsed.check(project, folder)?;
        Ok(parsed)
    }

    /// Writes the manifest as JSON.
    pub fn to_json(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|e| format!("world manifest: {e}"))
    }

    pub(super) fn check(&self, project: &Path, folder: &Path) -> Result<(), String> {
        let positive = |v: f32| v.is_finite() && v > 0.0;
        if !(positive(self.cell.x) && positive(self.cell.y) && positive(self.cell.z)) {
            return Err(format!(
                "world manifest: cell {} must be finite and positive on every axis",
                self.cell
            ));
        }
        if self.base.trim().is_empty() {
            return Err(
                "world manifest: no base scene; the base is always loaded and required".into(),
            );
        }
        listed_file(project, folder, &self.base, "base scene")?;
        let mut seen = std::collections::BTreeSet::new();
        for (index, piece) in self.pieces.iter().enumerate() {
            let name = format!("piece {index} ({})", piece.scene);
            piece.check_bounds(&name)?;
            if !seen.insert(paths::stored(&piece.scene)) {
                return Err(format!(
                    "world manifest: {name} repeats an earlier piece's scene"
                ));
            }
            listed_file(project, folder, &piece.scene, &name)?;
            let Some(stand_in) = &piece.stand_in else {
                continue;
            };
            if !seen.insert(paths::stored(stand_in)) {
                return Err(format!(
                    "world manifest: {name} names a stand-in another entry already names \
                     ({stand_in})"
                ));
            }
            listed_file(project, folder, stand_in, &format!("{name}'s stand-in"))?;
        }
        Ok(())
    }
}

impl Piece {
    fn check_bounds(&self, name: &str) -> Result<(), String> {
        let (min, max) = (self.min, self.max);
        if !(min.is_finite() && max.is_finite()) {
            return Err(format!(
                "world manifest: {name} has a NaN or infinite bound (min {min}, max {max})"
            ));
        }
        if min.cmpgt(max).any() {
            return Err(format!(
                "world manifest: {name} has min above max (min {min}, max {max})"
            ));
        }
        Ok(())
    }
}

/// A file present and inside the project, with the same escape rule `require` uses.
/// Presence is asked first: `paths::outside_root` cannot place an absent file under a
/// relative project (`Streaming.Open`'s is empty) and calls it outside.
fn listed_file(project: &Path, folder: &Path, file: &str, name: &str) -> Result<(), String> {
    let path = project.join(folder).join(file);
    if !path.is_file() {
        return Err(format!("world manifest: {name} is missing its file {file}"));
    }
    if paths::outside_root(&path, project).is_some() {
        return Err(format!(
            "world manifest: {name} escapes the project ({file})"
        ));
    }
    Ok(())
}
