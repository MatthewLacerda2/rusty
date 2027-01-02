//! What a bake stores of a reflection probe: its cube's file and its irradiance.

use std::path::{Path, PathBuf};

use glam::Vec3;

use crate::capture::CubemapCapture;
use crate::probe::bake::project_light_probe;
use crate::probe::capture::ProbeCapture;
use rusty_scene::lighting::sh::Sh9;
use rusty_scene::AmbientRadiance;

pub struct BakedCube {
    pub bytes: Vec<u8>,
    pub irradiance: Sh9,
}

pub const CUBE_PREFIX: &str = "reflection_probe_";

/// The one name both the run-to-end bake and the editor's stepped bake write.
pub fn cube_file(dir: &Path, i: usize) -> PathBuf {
    dir.join(format!("{CUBE_PREFIX}{i}.ktx2"))
}

/// The capture's irradiance SH, with open (sky) texels taking the ambient as the lightmap and a
/// light probe see them, so the forward pass's ratio of the cube to the lightmap is like for like.
pub fn stored_irradiance(
    mut cube: CubemapCapture,
    open: [Vec<bool>; 6],
    ambient: AmbientRadiance,
) -> Sh9 {
    for (face, open) in cube.faces.iter_mut().zip(&open) {
        for (texel, _) in face.iter_mut().zip(open).filter(|(_, &o)| o) {
            *texel = Vec3::ZERO;
        }
    }
    project_light_probe(&ProbeCapture { cube, open }, ambient)
}
