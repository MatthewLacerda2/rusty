use crate::capture::CubemapCapture;

pub struct ProbeCapture {
    pub cube: CubemapCapture,
    /// Per face in `CubemapFace::ALL` order, row-major: true where nothing covered the texel.
    pub open: [Vec<bool>; 6],
}

#[cfg(test)]
#[path = "capture_tests.rs"]
mod probe_capture_tests;
