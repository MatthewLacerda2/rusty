//! Six captured faces on the CPU, each row-major, top to bottom.

use glam::Vec3;

use crate::faces::CubemapFace;
use rusty_core::color::f16_to_f32;

pub struct CubemapCapture {
    pub resolution: u32,
    pub faces: [Vec<Vec3>; 6],
}

impl CubemapCapture {
    pub fn face(&self, face: CubemapFace) -> &[Vec3] {
        &self.faces[face as usize]
    }
}

/// The largest finite half float.
pub const HALF_MAX: f32 = 65504.0;

/// NaN to black, negatives to zero, +inf to `HALF_MAX`: one bad texel never poisons a mip or SH.
pub fn sanitize(c: f32) -> f32 {
    if c.is_nan() {
        0.0
    } else {
        c.clamp(0.0, HALF_MAX)
    }
}

pub fn decode_half_texels(bytes: &[u8]) -> Vec<Vec3> {
    let half = |b: &[u8]| sanitize(f16_to_f32(u16::from_le_bytes([b[0], b[1]])));
    (bytes.chunks_exact(8))
        .map(|t| Vec3::new(half(&t[..2]), half(&t[2..4]), half(&t[4..6])))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bad_half_texel_is_filtered_at_the_capture() {
        let texel = |r: u16| [r, 0x3c00, 0xbc00, 0x3c00].map(u16::to_le_bytes).concat();
        let bytes = [0x7e00, 0x7c00, 0xfc00].map(texel).concat();
        let got = decode_half_texels(&bytes);
        assert_eq!(got[0], Vec3::new(0.0, 1.0, 0.0), "NaN is black, -1 is zero");
        assert_eq!(got[1].x, HALF_MAX, "+inf is held at the largest half");
        assert_eq!(got[2].x, 0.0, "-inf is zero");
    }
}
