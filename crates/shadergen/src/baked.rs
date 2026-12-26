//! Every renderer reads an authored module through [`load`] (surface, ui, postfx, the
//! editor's preview), so a stale module is brought up to date in one place.

use std::path::Path;

use super::assemble::vertex;
use super::engine_shader_dir;
use super::params::{sidecar_path, ParamLayout};
use super::rebake::{self, Plan};

#[derive(Debug, Clone, PartialEq)]
pub struct Baked {
    pub source: String,
    pub params: Option<String>,
}

impl Baked {
    /// Whether a surface module's look or shape follows game time: a block that reads the clock, or
    /// a vertex hook of its own (the base only hands that hook the time).
    pub fn animated(&self) -> bool {
        vertex::replaced(&self.source) || self.reads_clock()
    }

    /// Whether a surface module's shadow follows only its mesh, its material and the light: a
    /// picture that turns to the light, not a plant that sways.
    pub fn casts_still(&self) -> bool {
        !self.reads_clock() && vertex::still(&self.source)
    }

    fn reads_clock(&self) -> bool {
        let mut lines = self.source.lines();
        lines.any(|line| line.contains(".time") && !line.contains("surface_vertex("))
    }

    pub fn layout(&self, wgsl: &Path) -> Result<ParamLayout, String> {
        let Some(json) = &self.params else {
            return Ok(ParamLayout::default());
        };
        serde_json::from_str(json).map_err(|e| format!("{}: {e}", sidecar_path(wgsl).display()))
    }
}

pub fn load(wgsl: &Path) -> Result<Baked, String> {
    load_against(wgsl, engine_shader_dir(), rebake::WRITES)
}

pub fn load_against(wgsl: &Path, engine_shaders: &str, writes: bool) -> Result<Baked, String> {
    if writes {
        rebake::refresh_against(wgsl, engine_shaders);
    } else {
        match rebake::plan(wgsl, engine_shaders) {
            Ok(Plan::Stale(_, source, params)) => {
                return Ok(Baked {
                    source,
                    params: Some(params),
                })
            }
            Ok(Plan::Unbaked | Plan::Current) => {}
            Err(e) => rebake::failed(wgsl, engine_shaders, &e),
        }
    }
    let source = std::fs::read_to_string(wgsl).map_err(|e| format!("{}: {e}", wgsl.display()))?;
    let params = match std::fs::read_to_string(sidecar_path(wgsl)) {
        Ok(json) => Some(json),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(format!("{}: {e}", sidecar_path(wgsl).display())),
    };
    Ok(Baked { source, params })
}

#[cfg(test)]
#[path = "animated_tests.rs"]
mod animated_tests;
#[cfg(test)]
#[path = "baked_tests.rs"]
mod tests;
