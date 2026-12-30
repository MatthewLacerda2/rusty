use super::Star;

/// Every star the naked eye sees under a dark sky, down to magnitude 6.5, over the whole sky.
pub const NAKED_EYE: u32 = 9_100;

/// Eight bytes a star, the brightest first: `make_catalogue.py` writes it, `catalogue.md` says
/// from what.
const CATALOGUE: &[u8] = include_bytes!("catalogue.bin");

pub fn brightest(count: u32) -> impl Iterator<Item = Star> {
    read(CATALOGUE).take(count as usize)
}

/// Little-endian: right ascension in 65536ths of a turn, then declination, magnitude and B-V in
/// hundredths, all signed but the first.
pub fn read(bytes: &[u8]) -> impl Iterator<Item = Star> + '_ {
    bytes.chunks_exact(8).map(|star| {
        let hundredths =
            |at: usize| f64::from(i16::from_le_bytes([star[at], star[at + 1]])) / 100.0;
        let turn = f64::from(u16::from_le_bytes([star[0], star[1]])) / 65_536.0;
        Star {
            place: [turn * 360.0, hundredths(2)],
            magnitude: hundredths(4),
            color_index: hundredths(6),
        }
    })
}
