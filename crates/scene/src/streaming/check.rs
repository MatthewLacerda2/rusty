//! Loading a manifest: every refusal names the piece (or the base) it is about.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use rusty_core::paths;

use super::manifest::{Piece, WorldManifest};

impl WorldManifest {
    /// Reads `manifest` (a project-relative path) and checks it against the project's
    /// files. The first problem found is the error, as a message naming the piece.
    pub fn load(project: &Path, manifest: &str) -> Result<Self, String> {
        let file = project.join(manifest);
        let text = std::fs::read_to_string(&file)
            .map_err(|e| format!("world manifest {manifest}: {e}"))?;
        let parsed: Self =
            serde_json::from_str(&text).map_err(|e| format!("world manifest {manifest}: {e}"))?;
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
        project_file(project, folder, &self.base, "base scene")?;
        let mut seen = BTreeSet::new();
        let mut stand_ins = BTreeSet::new();
        for (index, piece) in self.pieces.iter().enumerate() {
            let name = format!("piece {index} ({})", piece.scene);
            piece.check_bounds(&name)?;
            if !seen.insert(paths::stored(&piece.scene)) {
                return Err(format!(
                    "world manifest: {name} repeats an earlier piece's scene"
                ));
            }
            project_file(project, folder, &piece.scene, &name)?;
            if let Some(stand_in) = &piece.stand_in {
                let name = format!("{name}'s stand-in");
                let file = project_file(project, folder, stand_in, &name)?;
                if !stand_ins.insert(file) {
                    return Err(format!(
                        "world manifest: {name} is an earlier piece's too ({stand_in})"
                    ));
                }
            }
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

/// The real path of a file present and inside the project, with the same escape rule
/// `require` uses. Presence is asked first: `paths::outside_root` cannot place an absent
/// file under a relative project (`Streaming.Open`'s is empty) and calls it outside.
fn project_file(
    project: &Path,
    folder: &Path,
    listed: &str,
    name: &str,
) -> Result<PathBuf, String> {
    let file = project.join(folder).join(listed);
    if !file.is_file() {
        return Err(format!(
            "world manifest: {name} is missing its file {listed}"
        ));
    }
    if paths::outside_root(&file, project).is_some() {
        return Err(format!(
            "world manifest: {name} escapes the project ({listed})"
        ));
    }
    file.canonicalize()
        .map_err(|e| format!("world manifest: {name}: {listed}: {e}"))
}
